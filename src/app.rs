use std::{
    collections::{HashSet, VecDeque},
    sync::mpsc,
    thread,
    time::Instant,
};

use color_eyre::eyre::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{DefaultTerminal, widgets::ListState};

use crate::{
    config::{DEPTH_LEVELS, MAX_TAPE, POLL_KEYS, REFRESH_EVERY, UI_FPS},
    models::{BookLevel, Market, Trade},
    net::{AppMsg, Command},
    theme::Theme,
    ui,
};

const DEPTH_DELTA_LEVELS: usize = 5;

#[derive(Debug, Default)]
pub struct AppState {
    pub markets: Vec<Market>,
    selected_market_id: Option<String>,
    pub bids: Vec<BookLevel>,
    pub asks: Vec<BookLevel>,
    pub trades: VecDeque<Trade>,              // oldest -> newest
    pub trade_received_at: VecDeque<Instant>, // matches `trades` indices
    pub last_depth_bid: Option<f64>,
    pub last_depth_ask: Option<f64>,
    pub status: String,
    pub last_update: Option<Instant>,
    pub last_trade_flash: Option<Instant>,
    pub last_book_flash: Option<Instant>,
    pub intro_at: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct UiState {
    pub markets: ListState,
}

#[derive(Debug)]
pub struct App {
    running: bool,
    state: AppState,
    ui: UiState,
    cmd_tx: mpsc::Sender<Command>,
    msg_rx: mpsc::Receiver<AppMsg>,
    last_refresh: Instant,
    theme: Theme,
}

impl App {
    pub fn new(cmd_tx: mpsc::Sender<Command>, msg_rx: mpsc::Receiver<AppMsg>) -> Self {
        let mut ui = UiState::default();
        ui.markets.select(Some(0));

        let mut state = AppState::default();
        state.status = "Loading markets…".to_string();

        // kick off initial load
        let _ = cmd_tx.send(Command::LoadMarkets);

        Self {
            running: false,
            state,
            ui,
            cmd_tx,
            msg_rx,
            last_refresh: Instant::now(),
            theme: Theme::dark_modern(),
        }
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        self.running = true;

        while self.running {
            // Drain all messages from worker (don’t block UI)
            while let Ok(msg) = self.msg_rx.try_recv() {
                self.apply_msg(msg);
            }

            // periodic refresh (selected market)
            if self.last_refresh.elapsed() >= REFRESH_EVERY {
                self.last_refresh = Instant::now();
                if let Some(mid) = self.state.selected_market_id.clone() {
                    let _ = self.cmd_tx.send(Command::LoadTicker {
                        market_id: mid.clone(),
                    });
                    let _ = self.cmd_tx.send(Command::LoadMarketData {
                        market_id: mid,
                        depth_levels: DEPTH_LEVELS,
                        trade_count: 40,
                        precision: 6,
                    });
                }
            }

            terminal.draw(|f| ui::draw(f, &mut self.state, &mut self.ui, &self.theme))?;

            // handle keys with a timeout so the loop keeps ticking
            if event::poll(POLL_KEYS)? {
                if let Event::Key(k) = event::read()? {
                    if k.kind == KeyEventKind::Press {
                        self.on_key(k.code);
                    }
                }
            }

            // cap FPS
            thread::sleep(UI_FPS);
        }
        Ok(())
    }

    fn on_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') => self.running = false,
            KeyCode::Char('j') | KeyCode::Down => {
                self.select_next_market();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.select_prev_market();
            }
            KeyCode::Char('r') => {
                let _ = self.cmd_tx.send(Command::LoadMarkets);
                if let Some(mid) = self.state.selected_market_id.clone() {
                    let _ = self.cmd_tx.send(Command::LoadTicker {
                        market_id: mid.clone(),
                    });
                    let _ = self.cmd_tx.send(Command::LoadMarketData {
                        market_id: mid,
                        depth_levels: DEPTH_LEVELS,
                        trade_count: 40,
                        precision: 6,
                    });
                }
                self.state.status = "Refreshing…".to_string();
            }
            _ => {}
        }
    }

    fn select_next_market(&mut self) {
        let len = self.state.markets.len();
        if len == 0 {
            return;
        }
        let next = match self.ui.markets.selected() {
            Some(i) if i + 1 < len => i + 1,
            _ => 0,
        };
        self.ui.markets.select(Some(next));
        self.update_selected_market_id();
        self.request_selected_market_data();
    }

    fn select_prev_market(&mut self) {
        let len = self.state.markets.len();
        if len == 0 {
            return;
        }
        let prev = match self.ui.markets.selected() {
            Some(0) | None => len.saturating_sub(1),
            Some(i) => i - 1,
        };
        self.ui.markets.select(Some(prev));
        self.update_selected_market_id();
        self.request_selected_market_data();
    }

    fn update_selected_market_id(&mut self) {
        let idx = self.ui.markets.selected().unwrap_or(0);
        let next = self.state.markets.get(idx).map(|m| m.id.clone());
        if next != self.state.selected_market_id {
            self.state.selected_market_id = next;
            self.state.trades.clear();
            self.state.trade_received_at.clear();
            self.state.intro_at = None;
        }
    }

    fn request_selected_market_data(&mut self) {
        if let Some(mid) = self.state.selected_market_id.clone() {
            let _ = self.cmd_tx.send(Command::LoadTicker {
                market_id: mid.clone(),
            });
            let _ = self.cmd_tx.send(Command::LoadMarketData {
                market_id: mid,
                depth_levels: DEPTH_LEVELS,
                trade_count: 40,
                precision: 6,
            });
        }
    }

    fn apply_msg(&mut self, msg: AppMsg) {
        match msg {
            AppMsg::MarketsLoaded(markets) => {
                self.state.markets = markets;
                if self.state.markets.is_empty() {
                    self.state.status = "No markets returned.".to_string();
                    self.state.selected_market_id = None;
                    return;
                }
                // Keep current selection if possible
                let sel = self
                    .ui
                    .markets
                    .selected()
                    .unwrap_or(0)
                    .min(self.state.markets.len() - 1);
                self.ui.markets.select(Some(sel));
                self.update_selected_market_id();
                self.request_selected_market_data();
                self.state.status = "Live".to_string();
                self.state.last_update = Some(Instant::now());
            }
            AppMsg::MarketDataLoaded { bids, asks, trades } => {
                if self.state.intro_at.is_none() {
                    self.state.intro_at = Some(Instant::now());
                }
                self.state.last_depth_bid = depth_sum(&self.state.bids, DEPTH_DELTA_LEVELS);
                self.state.last_depth_ask = depth_sum(&self.state.asks, DEPTH_DELTA_LEVELS);
                self.state.bids = bids;
                self.state.asks = asks;
                self.state.last_book_flash = Some(Instant::now());

                let mut seen: HashSet<(String, u8, u64, u64)> =
                    HashSet::with_capacity(self.state.trades.len().saturating_mul(2));
                for t in self.state.trades.iter() {
                    seen.insert(trade_sig(t));
                }

                // trades come as newest->oldest from API sometimes; we normalize to oldest->newest
                let mut added = false;
                for t in trades.into_iter().rev() {
                    let sig = trade_sig(&t);
                    if seen.insert(sig) {
                        self.push_trade(t);
                        added = true;
                    }
                }
                if added {
                    self.state.last_trade_flash = Some(Instant::now());
                }
                self.state.status = "Live".to_string();
                self.state.last_update = Some(Instant::now());
            }
            AppMsg::TickerLoaded {
                market_id,
                last,
                change_24h,
                quote_volume_24h,
            } => {
                if let Some(m) = self.state.markets.iter_mut().find(|m| m.id == market_id) {
                    m.last = last;
                    m.change_24h = change_24h;
                    m.quote_volume_24h = quote_volume_24h;
                }
                self.state.last_update = Some(Instant::now());
            }
            AppMsg::Status(s) => {
                self.state.status = s;
            }
            AppMsg::Error(e) => {
                self.state.status = format!("Error: {e}");
            }
        }
    }

    fn push_trade(&mut self, t: Trade) {
        self.state.trades.push_back(t);
        self.state.trade_received_at.push_back(Instant::now());
        while self.state.trades.len() > MAX_TAPE {
            self.state.trades.pop_front();
            self.state.trade_received_at.pop_front();
        }
    }
}

fn trade_sig(t: &Trade) -> (String, u8, u64, u64) {
    let side = match t.side {
        crate::models::Side::Buy => 1u8,
        crate::models::Side::Sell => 2u8,
    };
    (t.ts.clone(), side, t.price.to_bits(), t.size.to_bits())
}

fn depth_sum(levels: &[BookLevel], n: usize) -> Option<f64> {
    if levels.is_empty() {
        return None;
    }
    Some(levels.iter().take(n).map(|l| l.size).sum())
}
