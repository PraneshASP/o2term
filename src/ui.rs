use std::{
    cmp::Ordering,
    time::{Duration, Instant},
};

use crate::{
    app::{AppState, UiState},
    config::{DEPTH_LEVELS, DISPLAY_SCALE, NUM_DECIMALS, PRICE_DECIMALS},
    models::Side,
    theme::Theme,
};
use chrono::{DateTime, Local, LocalResult, NaiveDateTime, TimeZone};
use ratatui::widgets::canvas::{Canvas, Line as CanvasLine};
use ratatui::{
    Frame,
    layout::Layout,
    text::{Span, Text},
};
use ratatui::{prelude::*, widgets::*};

const FLOW_TABLE_ROWS: u16 = 9;
const FLOW_PANEL_HEIGHT: u16 = 2 + 1 + FLOW_TABLE_ROWS;

const ORDERBOOK_SIZE_W: usize = 16;
const ORDERBOOK_PRICE_W: usize = 18;
const ORDERBOOK_USD_W: usize = 16;
const ORDERBOOK_GAP_W: usize = 1;

const TAPE_TIME_W: usize = 8;
const TAPE_SIDE_W: usize = 4;
const TAPE_PRICE_W: usize = 18;
const TAPE_SIZE_W: usize = 16;
const TAPE_USD_W: usize = 16;
const TAPE_GAP_W: usize = 1;
const TAPE_TEXT_W: u16 =
    (TAPE_TIME_W + TAPE_GAP_W + TAPE_SIDE_W + TAPE_GAP_W + TAPE_PRICE_W + TAPE_GAP_W + TAPE_SIZE_W)
        as u16;
const TAPE_TEXT_W_USD: u16 = (TAPE_TIME_W
    + TAPE_GAP_W
    + TAPE_SIDE_W
    + TAPE_GAP_W
    + TAPE_PRICE_W
    + TAPE_GAP_W
    + TAPE_SIZE_W
    + TAPE_GAP_W
    + TAPE_USD_W) as u16;

const INTRO_REVEAL_MS: u64 = 650;

pub fn draw(frame: &mut Frame, state: &mut AppState, ui: &mut UiState, theme: &Theme) {
    // background fill
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.bg)),
        frame.area(),
    );

    draw_main(frame, state, ui, theme);
}

fn draw_main(frame: &mut Frame, state: &mut AppState, ui: &mut UiState, theme: &Theme) {
    // outer layout: top gradient bar + main + footer
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(frame.area());

    render_gradient_bar(frame, outer[0], theme);

    let main = outer[1];
    let footer = outer[2];

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(main);

    let left_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(8),
            Constraint::Length(8),
            Constraint::Length(5),
            Constraint::Max(15),
        ])
        .split(columns[0]);
    let right_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(FLOW_PANEL_HEIGHT)])
        .split(columns[2]);

    render_markets(frame, left_rows[0], state, ui, theme);
    render_widget_micro_chart(frame, left_rows[1], state, theme);
    render_widget_pressure(frame, left_rows[2], state, theme);
    render_stats(frame, left_rows[3], state, ui, theme);
    render_center(frame, columns[1], state, theme);
    render_tape(frame, right_rows[0], state, theme);
    render_flow(frame, right_rows[1], state, theme);

    render_footer(frame, footer, state, theme);
}

fn panel<'a>(title: &'a str, theme: &Theme) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .title(Span::styled(format!(" {title} "), theme.panel_title))
        .style(Style::default().bg(theme.bg).fg(theme.fg))
}

fn render_gradient_bar(frame: &mut Frame, area: Rect, theme: &Theme) {
    // “gradient-ish” top bar: spans with slightly shifting RGB.
    // Looks modern in truecolor terminals; falls back gracefully.
    let w = area.width.max(1) as usize;
    let mut spans = Vec::with_capacity(w);

    for i in 0..w {
        let t = i as f32 / (w.saturating_sub(1).max(1)) as f32;
        // blend accent -> accent2
        let (r1, g1, b1) = rgb(theme.accent);
        let (r2, g2, b2) = rgb(theme.accent2);
        let r = lerp(r1, r2, t);
        let g = lerp(g1, g2, t);
        let b = lerp(b1, b2, t);

        spans.push(Span::styled(
            "▔",
            Style::default().fg(Color::Rgb(r, g, b)).bg(theme.bg),
        ));
    }

    let line = Line::from(spans);
    frame.render_widget(Paragraph::new(line), area);
}

fn rgb(c: Color) -> (u8, u8, u8) {
    match c {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (180, 180, 180),
    }
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    let af = a as f32;
    let bf = b as f32;
    (af + (bf - af) * t).round().clamp(0.0, 255.0) as u8
}

fn render_markets(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    ui: &mut UiState,
    theme: &Theme,
) {
    let block = panel("Markets", theme);
    let inner = inset(block.inner(area), 1, 0);
    frame.render_widget(block, area);

    let selected_symbol = {
        let idx = ui.markets.selected().unwrap_or(0);
        state
            .markets
            .get(idx)
            .or_else(|| state.markets.first())
            .map(|m| m.symbol.clone())
    };

    if inner.height >= 1 {
        let header = Line::from(vec![
            Span::styled(
                format!("{:<12}", "SYMBOL"),
                Style::default().fg(theme.muted),
            ),
            Span::raw(" "),
            Span::styled(format!("{:>18}", "LAST"), Style::default().fg(theme.muted)),
            Span::raw(" "),
            Span::styled(
                format!("{:>14}", "CHANGE"),
                Style::default().fg(theme.muted),
            ),
        ]);
        let header_area = Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(header).style(Style::default().bg(Color::Rgb(18, 24, 36))),
            header_area,
        );
    }

    let items: Vec<ListItem> = state
        .markets
        .iter()
        .map(|m| {
            let sym = format!("{:<12}", m.symbol);
            let last = fmt_price(m.last);
            let chg = format!("{:>14}", format!("{:+.2}%", m.change_24h));
            let chg_style = if m.change_24h >= 0.0 {
                Style::default().fg(theme.buy)
            } else {
                Style::default().fg(theme.sell)
            };

            let line = Line::from(vec![
                Span::styled(sym, Style::default().fg(theme.fg)),
                Span::raw(" "),
                Span::styled(format!("{:>18}", last), Style::default().fg(theme.muted)),
                Span::raw(" "),
                Span::styled(chg, chg_style),
            ]);
            ListItem::new(line)
        })
        .collect();

    let list_area = Rect {
        x: inner.x,
        y: inner.y.saturating_add(1),
        width: inner.width,
        height: inner.height.saturating_sub(2),
    };

    let list = List::new(items)
        .highlight_symbol("▌ ")
        .highlight_style(Style::default().fg(theme.accent).bg(Color::Rgb(24, 34, 50)));

    frame.render_stateful_widget(list, list_area, &mut ui.markets);

    // bottom link row inside the panel
    if inner.height >= 2 {
        let hint_area = Rect {
            x: inner.x,
            y: inner.y + inner.height - 1,
            width: inner.width,
            height: 1,
        };

        let url = selected_symbol
            .as_deref()
            .map(o2_trade_url)
            .unwrap_or_default();

        let line = if url.is_empty() {
            Line::from(vec![
                Span::styled("View on o2.app ", Style::default().fg(theme.muted)),
                Span::styled("—", Style::default().fg(theme.muted)),
            ])
        } else {
            Line::from(vec![
                Span::styled("🔥 Trade on o2: ", Style::default().fg(theme.muted)),
                Span::styled(
                    fit_to_width(url, hint_area.width as usize),
                    Style::default().fg(theme.accent),
                ),
            ])
        };
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(theme.bg)),
            hint_area,
        );
    }
}

fn render_stats(frame: &mut Frame, area: Rect, state: &AppState, ui: &UiState, theme: &Theme) {
    let block = panel("Market Stats", theme);
    let inner = inset(block.inner(area), 1, 0);
    frame.render_widget(block, area);

    if inner.height < 5 {
        return;
    }

    let selected = selected_market(state, ui);
    let sym = selected
        .map(|m| m.symbol.clone())
        .unwrap_or_else(|| "-".to_string());
    let vol_24h = selected
        .and_then(|m| m.quote_volume_24h)
        .map(|v| fmt_usd(v / DISPLAY_SCALE))
        .unwrap_or_else(|| "-".to_string());
    let change = selected.map(|m| m.change_24h).unwrap_or(0.0);
    let change_style = if change >= 0.0 { theme.buy } else { theme.sell };

    let best_bid = state.bids.first().map(|l| l.price);
    let best_ask = state.asks.first().map(|l| l.price);
    let bid_s = best_bid.map(fmt_price).unwrap_or_else(|| "-".to_string());
    let ask_s = best_ask.map(fmt_price).unwrap_or_else(|| "-".to_string());

    let (mid_s, spr_s, spr_bps) = match (best_bid, best_ask) {
        (Some(b), Some(a)) if a > 0.0 && b > 0.0 => {
            let mid = (a + b) / 2.0;
            let spr = a - b;
            let bps = if mid > 0.0 {
                (spr / mid) * 10_000.0
            } else {
                0.0
            };
            (fmt_price(mid), fmt_price(spr), Some(bps))
        }
        _ => ("-".to_string(), "-".to_string(), None),
    };

    let bid_depth = depth_sum(&state.bids, 5);
    let ask_depth = depth_sum(&state.asks, 5);
    let last_trade = state.trades.back();
    let label_style = Style::default().fg(theme.muted);

    let cell = |label: &'static str, value: String, value_style: Style| -> Cell<'static> {
        Cell::from(Text::from(vec![
            Line::from(Span::styled(label, label_style)),
            Line::from(Span::styled(
                value,
                value_style.add_modifier(Modifier::BOLD),
            )),
        ]))
    };

    let last_trade_price = last_trade
        .map(|t| fmt_price(t.price))
        .unwrap_or_else(|| "-".to_string());
    let last_trade_time = last_trade
        .map(|t| fmt_trade_time(&t.ts))
        .unwrap_or_else(|| "-".to_string());

    let row_margin = if inner.height >= 8 { 1 } else { 0 };

    let row1 = Row::new(vec![
        cell("Symbol", sym, Style::default().fg(theme.fg)),
        cell("Vol 24h", vol_24h, Style::default().fg(theme.fg)),
        cell(
            "Change",
            format!("{:+.2}%", change),
            Style::default().fg(change_style),
        ),
        cell("Mid", mid_s, Style::default().fg(theme.fg)),
    ])
    .height(2)
    .bottom_margin(row_margin);
    let row2 = Row::new(vec![
        cell("Bid", bid_s, Style::default().fg(theme.buy)),
        cell("Ask", ask_s, Style::default().fg(theme.sell)),
        cell("Spread", spr_s, Style::default().fg(theme.accent)),
        cell(
            "Spr bps",
            spr_bps
                .map(|v| format!("{:.1}", v))
                .unwrap_or_else(|| "-".to_string()),
            Style::default().fg(theme.muted),
        ),
    ])
    .height(2)
    .bottom_margin(row_margin);
    let row3 = Row::new(vec![
        cell(
            "D5 Bid",
            fmt_size(bid_depth),
            Style::default().fg(theme.buy),
        ),
        cell(
            "D5 Ask",
            fmt_size(ask_depth),
            Style::default().fg(theme.sell),
        ),
        cell("Last Trd", last_trade_price, Style::default().fg(theme.fg)),
        cell(
            "Last Time",
            last_trade_time,
            Style::default().fg(theme.muted),
        ),
    ])
    .height(2);

    let table = Table::new(
        vec![row1, row2, row3],
        [
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ],
    )
    .column_spacing(2)
    .style(Style::default().bg(theme.bg));

    frame.render_widget(table, inner);
}

fn render_flow(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Flow", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 3 {
        return;
    }

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner);

    let (buy_count, sell_count, buy_vol, sell_vol) = trade_stats(state, 40);
    let total = buy_count + sell_count;
    let ratio = if total > 0 {
        buy_count as f64 / total as f64
    } else {
        0.5
    };

    let vol_total = buy_vol + sell_vol;
    let vol_ratio = if vol_total > 0.0 {
        buy_vol / vol_total
    } else {
        0.5
    };
    let vol_label = format!("VOLB {} / VOLS {}", fmt_size(buy_vol), fmt_size(sell_vol));
    let vol_gauge = Gauge::default()
        .ratio(vol_ratio)
        .label(vol_label)
        .gauge_style(Style::default().fg(theme.accent).bg(Color::Rgb(18, 24, 36)))
        .style(Style::default().fg(theme.muted));
    frame.render_widget(vol_gauge, sections[0]);

    let body_area = sections[1];

    let last_trade = state.trades.back();
    let last_cell = if let Some(last) = last_trade {
        let (side, side_style) = match last.side {
            Side::Buy => ("BUY", Style::default().fg(theme.buy)),
            Side::Sell => ("SELL", Style::default().fg(theme.sell)),
        };
        Cell::from(Line::from(vec![
            Span::styled(side, side_style),
            Span::raw(" "),
            Span::styled(fmt_price(last.price), Style::default().fg(theme.fg)),
        ]))
    } else {
        Cell::from("-").style(Style::default().fg(theme.muted))
    };

    let trades_row = Row::new(vec![
        Cell::from("Trades").style(Style::default().fg(theme.muted)),
        Cell::from(format!("B {buy_count} / S {sell_count}")).style(Style::default().fg(theme.fg)),
    ]);

    let stats_10s = trade_side_stats_in_last_secs(state, 10);
    let vol_10s = stats_10s
        .map(|(buy, sell, _)| fmt_size(buy + sell))
        .unwrap_or_else(|| "-".to_string());
    let vol_10s_row = Row::new(vec![
        Cell::from("Vol 10s").style(Style::default().fg(theme.muted)),
        Cell::from(vol_10s).style(Style::default().fg(theme.accent)),
    ]);

    let trades_10s = stats_10s
        .map(|(_, _, count)| count.to_string())
        .unwrap_or_else(|| "-".to_string());
    let trades_10s_row = Row::new(vec![
        Cell::from("Trades 10s").style(Style::default().fg(theme.muted)),
        Cell::from(trades_10s).style(Style::default().fg(theme.fg)),
    ]);

    let avg_10s = stats_10s
        .and_then(|(buy, sell, count)| {
            if count > 0 {
                Some((buy + sell) / count as f64)
            } else {
                None
            }
        })
        .map(fmt_size)
        .unwrap_or_else(|| "-".to_string());
    let avg_10s_row = Row::new(vec![
        Cell::from("Avg 10s").style(Style::default().fg(theme.muted)),
        Cell::from(avg_10s).style(Style::default().fg(theme.fg)),
    ]);

    let bs_10s = stats_10s
        .map(|(buy, sell, _)| format!("B {} / S {}", fmt_size(buy), fmt_size(sell)))
        .unwrap_or_else(|| "-".to_string());
    let bs_10s_row = Row::new(vec![
        Cell::from("B/S Vol 10s").style(Style::default().fg(theme.muted)),
        Cell::from(bs_10s).style(Style::default().fg(theme.fg)),
    ]);

    let stats_60s = trade_side_stats_in_last_secs(state, 60);
    let vol_60s = stats_60s
        .map(|(buy, sell, _)| fmt_size(buy + sell))
        .unwrap_or_else(|| "-".to_string());
    let vol_60s_row = Row::new(vec![
        Cell::from("Vol 60s").style(Style::default().fg(theme.muted)),
        Cell::from(vol_60s).style(Style::default().fg(theme.accent)),
    ]);

    let avg_size = if total > 0 {
        Some((buy_vol + sell_vol) / total as f64)
    } else {
        None
    };
    let avg_row = Row::new(vec![
        Cell::from("Avg size").style(Style::default().fg(theme.muted)),
        Cell::from(avg_size.map(fmt_size).unwrap_or_else(|| "-".to_string()))
            .style(Style::default().fg(theme.fg)),
    ]);

    let buy_pct = ratio * 100.0;
    let sell_pct = 100.0 - buy_pct;
    let pct_row = Row::new(vec![
        Cell::from("Buy/Sell %").style(Style::default().fg(theme.muted)),
        Cell::from(format!("B {buy_pct:.1}% / S {sell_pct:.1}%"))
            .style(Style::default().fg(theme.muted)),
    ]);

    let rows = vec![
        Row::new(vec![
            Cell::from("Last").style(Style::default().fg(theme.muted)),
            last_cell,
        ]),
        trades_row,
        vol_10s_row,
        trades_10s_row,
        avg_10s_row,
        bs_10s_row,
        vol_60s_row,
        avg_row,
        pct_row,
    ];

    let table = Table::new(rows, [Constraint::Length(12), Constraint::Min(8)])
        .column_spacing(1)
        .style(Style::default().bg(theme.bg));
    frame.render_widget(table, body_area);
}

fn render_widget_pressure(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Buy/Sell Pressure", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 1 {
        return;
    }

    let stats = trade_side_stats_in_last_secs(state, 20);
    let Some((buy, sell, count)) = stats else {
        let empty = Paragraph::new("No trades")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    };

    let total = buy + sell;
    let ratio = if total > 0.0 { buy / total } else { 0.5 };
    let buy_pct = ratio * 100.0;
    let sell_pct = 100.0 - buy_pct;
    if inner.height == 1 {
        render_pressure_bar(frame, inner, ratio, theme);
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner);

    let header = Line::from(vec![
        Span::styled("20s ", Style::default().fg(theme.muted)),
        Span::styled(format!("{count}"), Style::default().fg(theme.fg)),
        Span::raw("  "),
        Span::styled("B ", Style::default().fg(theme.muted)),
        Span::styled(fmt_size(buy), Style::default().fg(theme.buy)),
        Span::raw("  "),
        Span::styled("S ", Style::default().fg(theme.muted)),
        Span::styled(fmt_size(sell), Style::default().fg(theme.sell)),
        Span::raw("  "),
        Span::styled(format!("B {buy_pct:.0}%"), Style::default().fg(theme.buy)),
        Span::raw(" / "),
        Span::styled(format!("S {sell_pct:.0}%"), Style::default().fg(theme.sell)),
    ]);
    frame.render_widget(
        Paragraph::new(header).style(Style::default().bg(theme.bg)),
        rows[0],
    );
    render_pressure_bar(frame, rows[1], ratio, theme);
}

fn render_pressure_bar(frame: &mut Frame, area: Rect, ratio: f64, theme: &Theme) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let ratio = ratio.clamp(0.0, 1.0);
    let buy_w = ((area.width as f64) * ratio).round() as u16;
    let buy_w = buy_w.min(area.width);
    let sell_w = area.width.saturating_sub(buy_w);

    frame.render_widget(Block::default().style(Style::default().bg(theme.bg)), area);

    if buy_w > 0 {
        let buy_area = Rect {
            x: area.x,
            y: area.y,
            width: buy_w,
            height: area.height,
        };
        frame.render_widget(
            Block::default().style(Style::default().bg(theme.buy)),
            buy_area,
        );
    }

    if sell_w > 0 {
        let sell_area = Rect {
            x: area.x + area.width.saturating_sub(sell_w),
            y: area.y,
            width: sell_w,
            height: area.height,
        };
        frame.render_widget(
            Block::default().style(Style::default().bg(theme.sell)),
            sell_area,
        );
    }
}

fn render_widget_micro_chart(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Pulse", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 1 {
        return;
    }

    let prices = bucketed_trade_prices(state, 1, inner.width as usize);
    let series = prices;
    if series.len() < 2 {
        let empty = Paragraph::new("No trades")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    }

    let max_points = inner.width.max(1) as usize;
    let series = if series.len() > max_points {
        series[series.len() - max_points..].to_vec()
    } else {
        series
    };

    if inner.height == 1 {
        let change = series.last().unwrap_or(&0.0) - series.first().unwrap_or(&0.0);
        let ch_style = if change >= 0.0 { theme.buy } else { theme.sell };
        let line = Line::from(vec![
            Span::styled("Pulse ", Style::default().fg(theme.muted)),
            Span::styled(
                if change >= 0.0 { "▲" } else { "▼" },
                Style::default().fg(ch_style).add_modifier(Modifier::BOLD),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(line)
                .alignment(Alignment::Center)
                .style(Style::default().bg(theme.bg)),
            inner,
        );
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let points: Vec<(f64, f64)> = series
        .iter()
        .enumerate()
        .map(|(i, v)| (i as f64, *v))
        .collect();
    let (_first, _last, min, max) = price_stats(&series);
    let pad_y = (max - min).abs().max(1.0) * 0.05;
    let y_bounds = [min - pad_y, max + pad_y];
    let x_bounds = [0.0, (points.len().saturating_sub(1)) as f64];

    // Use Canvas instead of Chart so we don't pay for axis gutters; the plot uses the full width.
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.bg)),
        rows[0],
    );
    let canvas = Canvas::default()
        .marker(symbols::Marker::Braille)
        .x_bounds(x_bounds)
        .y_bounds(y_bounds)
        .paint(|ctx| {
            for w in 1..points.len() {
                let (x1, y1) = points[w - 1];
                let (x2, y2) = points[w];
                ctx.draw(&CanvasLine {
                    x1,
                    y1,
                    x2,
                    y2,
                    color: theme.accent,
                });
            }
        });
    frame.render_widget(canvas, rows[0]);

    let (first, last, min, max) = price_stats(&series);
    let change = if first > 0.0 {
        Some(((last - first) / first) * 100.0)
    } else {
        None
    };
    let range_bps = if min > 0.0 && max > 0.0 {
        let mid = (min + max) / 2.0;
        if mid > 0.0 {
            Some(((max - min) / mid) * 10_000.0)
        } else {
            None
        }
    } else {
        None
    };
    let change_style = match change {
        Some(v) if v >= 0.0 => theme.buy,
        Some(_) => theme.sell,
        None => theme.muted,
    };

    let label = Line::from(vec![
        Span::styled("Last ", Style::default().fg(theme.muted)),
        Span::styled(fmt_price(last), Style::default().fg(theme.fg)),
        Span::raw("  "),
        Span::styled("Chg ", Style::default().fg(theme.muted)),
        Span::styled(
            change
                .map(|v| format!("{:+.4}%", v))
                .unwrap_or_else(|| "-".to_string()),
            Style::default().fg(change_style),
        ),
        Span::raw("  "),
        Span::styled("Rng ", Style::default().fg(theme.muted)),
        Span::styled(
            range_bps
                .map(|v| format!("{:.1} bps", v))
                .unwrap_or_else(|| "-".to_string()),
            Style::default().fg(theme.muted),
        ),
        Span::raw("  "),
        Span::styled("• 1s median", theme.dim),
    ]);
    frame.render_widget(
        Paragraph::new(label).style(Style::default().bg(theme.bg)),
        rows[1],
    );
}

fn render_widget_orderbook_depth(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Orderbook Depth", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 || inner.width < 6 {
        return;
    }

    let footer = inner.height >= 3;
    let depth_rows = inner
        .height
        .saturating_sub(if footer { 1 } else { 0 })
        .min(DEPTH_LEVELS as u16) as usize;
    if depth_rows == 0 {
        return;
    }

    let bid_series = depth_series(&state.bids, depth_rows);
    let ask_series = depth_series(&state.asks, depth_rows);

    if bid_series.is_empty() && ask_series.is_empty() {
        let empty = Paragraph::new("No depth")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    }

    let mut center_width = 1;
    if inner.width >= 16 {
        center_width = 2;
    }
    let side_width = inner.width.saturating_sub(center_width) / 2;
    if side_width == 0 {
        return;
    }
    let center_width = inner.width - side_width * 2;

    let max_depth = bid_series
        .iter()
        .chain(ask_series.iter())
        .fold(0.0_f64, |acc, v| acc.max(*v))
        .max(1e-9);
    let bid_total = *bid_series.last().unwrap_or(&0.0);
    let ask_total = *ask_series.last().unwrap_or(&0.0);

    for i in 0..depth_rows {
        let row_area = Rect {
            x: inner.x,
            y: inner.y + i as u16,
            width: inner.width,
            height: 1,
        };
        let zebra = if i % 2 == 0 {
            Color::Rgb(14, 20, 32)
        } else {
            theme.bg
        };
        frame.render_widget(Block::default().style(Style::default().bg(zebra)), row_area);

        let bid_depth = *bid_series.get(i).unwrap_or(&0.0);
        let ask_depth = *ask_series.get(i).unwrap_or(&0.0);
        let bid_w = if bid_depth > 0.0 {
            ((bid_depth / max_depth) * side_width as f64).ceil() as u16
        } else {
            0
        };
        let ask_w = if ask_depth > 0.0 {
            ((ask_depth / max_depth) * side_width as f64).ceil() as u16
        } else {
            0
        };

        let bid_w = bid_w.min(side_width);
        let ask_w = ask_w.min(side_width);

        let left_pad = side_width.saturating_sub(ask_w) as usize;
        let right_pad = side_width.saturating_sub(bid_w) as usize;

        let line = Line::from(vec![
            Span::raw(" ".repeat(left_pad)),
            Span::styled("█".repeat(ask_w as usize), Style::default().fg(theme.sell)),
            Span::styled(
                "│".repeat(center_width as usize),
                Style::default().fg(theme.border),
            ),
            Span::styled("█".repeat(bid_w as usize), Style::default().fg(theme.buy)),
            Span::raw(" ".repeat(right_pad)),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(zebra)),
            row_area,
        );
    }

    if footer {
        let footer_area = Rect {
            x: inner.x,
            y: inner.y + inner.height - 1,
            width: inner.width,
            height: 1,
        };
        let label = Line::from(vec![
            Span::styled("Ask ", Style::default().fg(theme.muted)),
            Span::styled(fmt_size(ask_total), Style::default().fg(theme.sell)),
            Span::raw("  "),
            Span::styled("Bid ", Style::default().fg(theme.muted)),
            Span::styled(fmt_size(bid_total), Style::default().fg(theme.buy)),
        ]);
        frame.render_widget(
            Paragraph::new(label).style(Style::default().bg(theme.bg)),
            footer_area,
        );
    }
}

fn render_center(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if area.height < 8 {
        render_orderbook(frame, area, state, theme);
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
        .split(area);

    render_orderbook(frame, rows[0], state, theme);
    render_widget_orderbook_depth(frame, rows[1], state, theme);
}

fn centered_h(area: Rect, width: u16) -> Rect {
    if width >= area.width {
        return area;
    }
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y,
        width,
        height: area.height,
    }
}

fn inset(area: Rect, pad_x: u16, pad_y: u16) -> Rect {
    let pad_x = pad_x.min(area.width / 2);
    let pad_y = pad_y.min(area.height / 2);
    Rect {
        x: area.x + pad_x,
        y: area.y + pad_y,
        width: area.width.saturating_sub(pad_x * 2),
        height: area.height.saturating_sub(pad_y * 2),
    }
}

fn smoothstep01(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn fade01(elapsed: Duration, duration: Duration) -> f32 {
    let duration_s = duration.as_secs_f32().max(0.001);
    smoothstep01((elapsed.as_secs_f32() / duration_s).clamp(0.0, 1.0))
}

fn row_fade(start: Option<Instant>, row: usize, total_rows: usize, duration: Duration) -> f32 {
    let Some(t0) = start else {
        return 1.0;
    };
    let total_rows = total_rows.max(1) as f32;
    let duration_s = duration.as_secs_f32().max(0.001);
    let step_s = duration_s / total_rows;
    let fade_s = (step_s * 3.0).max(0.12);

    let elapsed_s = t0.elapsed().as_secs_f32();
    let row_start_s = row as f32 * step_s;
    smoothstep01((elapsed_s - row_start_s) / fade_s)
}

fn render_orderbook(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Order Book", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 4 {
        return;
    }

    let header_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: 1,
    };
    let text_width_base = (ORDERBOOK_SIZE_W + ORDERBOOK_GAP_W + ORDERBOOK_PRICE_W) as u16;
    let text_width_usd = (ORDERBOOK_SIZE_W
        + ORDERBOOK_GAP_W
        + ORDERBOOK_PRICE_W
        + ORDERBOOK_GAP_W
        + ORDERBOOK_USD_W) as u16;
    let show_usd = inner.width >= text_width_usd;
    let text_width = if show_usd {
        text_width_usd
    } else {
        text_width_base
    };
    let header_text_area = centered_h(header_area, text_width);
    let header = Line::from(vec![
        Span::styled(
            format!(
                "{:^width$}",
                if show_usd { "SIZE" } else { "SIZE · USD" },
                width = ORDERBOOK_SIZE_W
            ),
            Style::default().fg(theme.muted),
        ),
        Span::raw(" "),
        Span::styled(
            format!("{:^width$}", "PRICE", width = ORDERBOOK_PRICE_W),
            Style::default().fg(theme.accent),
        ),
        Span::raw(if show_usd { " " } else { "" }),
        Span::styled(
            if show_usd {
                format!("{:^width$}", "USD", width = ORDERBOOK_USD_W)
            } else {
                String::new()
            },
            Style::default().fg(theme.muted),
        ),
    ]);
    frame.render_widget(
        Block::default().style(Style::default().bg(Color::Rgb(18, 24, 36))),
        header_area,
    );
    frame.render_widget(
        Paragraph::new(header).style(Style::default().bg(Color::Rgb(18, 24, 36))),
        header_text_area,
    );

    let remaining_height = inner.height.saturating_sub(1);
    let depth_rows = (remaining_height.saturating_sub(1) / 2).min(DEPTH_LEVELS as u16);

    // split inner vertically: asks (top), mid spread line, bids (bottom)
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(depth_rows),
            Constraint::Length(1),
            Constraint::Length(depth_rows),
        ])
        .split(inner);

    render_book_side(
        frame,
        rows[1],
        &state.asks,
        theme,
        true,
        show_usd,
        state.intro_at,
    );
    render_spread_line(frame, rows[2], state, theme, show_usd);
    render_book_side(
        frame,
        rows[3],
        &state.bids,
        theme,
        false,
        show_usd,
        state.intro_at,
    );
}

fn render_book_side(
    frame: &mut Frame,
    area: Rect,
    levels: &[crate::models::BookLevel],
    theme: &Theme,
    is_ask: bool,
    show_usd: bool,
    intro_at: Option<Instant>,
) {
    let mut lines = Vec::new();
    let h = area.height as usize;
    let text_width = if show_usd {
        (ORDERBOOK_SIZE_W + ORDERBOOK_GAP_W + ORDERBOOK_PRICE_W + ORDERBOOK_GAP_W + ORDERBOOK_USD_W)
            as u16
    } else {
        (ORDERBOOK_SIZE_W + ORDERBOOK_GAP_W + ORDERBOOK_PRICE_W) as u16
    };
    let text_area = centered_h(area, text_width);

    let visible: Vec<&crate::models::BookLevel> = levels.iter().take(h).collect();
    let visible_len = visible.len();
    let (mut min_p, mut max_p) = (f64::MAX, f64::MIN);
    for lvl in visible.iter().copied() {
        if lvl.price > 0.0 {
            min_p = min_p.min(lvl.price);
            max_p = max_p.max(lvl.price);
        }
    }

    for i in 0..h {
        // Asks: show higher asks at the top and best (lowest) ask at the bottom.
        // Bids: keep best (highest) bid at the top.
        let lvl = if is_ask {
            let pad = h.saturating_sub(visible_len);
            if i < pad {
                None
            } else {
                let j = visible_len.saturating_sub(1).saturating_sub(i - pad);
                visible.get(j).copied()
            }
        } else {
            visible.get(i).copied()
        };

        let (price, size, has_data) = if let Some(l) = lvl {
            let has = l.price > 0.0 && l.size > 0.0;
            (l.price, l.size, has)
        } else {
            (0.0, 0.0, false)
        };

        let fade = row_fade(intro_at, i, h, Duration::from_millis(INTRO_REVEAL_MS));
        let p = if has_data {
            fmt_price(price)
        } else {
            String::new()
        };
        let usd = if has_data {
            fmt_usd_value(price, size)
        } else {
            String::new()
        };
        let s = if has_data {
            fmt_qty(size)
        } else {
            String::new()
        };
        let size_cell = if show_usd {
            s
        } else if has_data {
            fit_to_width(format!("{s} {usd}"), ORDERBOOK_SIZE_W)
        } else {
            String::new()
        };
        let zebra_target = if i % 2 == 0 {
            Color::Rgb(14, 20, 32)
        } else {
            theme.bg
        };
        let zebra = blend_color(theme.bg, zebra_target, fade);

        // Compose one line: [size][price] aligned; with a soft bar behind.
        // We draw the bar first as a full-width block segment, then overlay text as spans.
        // (In terminal TUIs, “gradient” == subtle background shades + consistent spacing.)
        let mut spans = Vec::new();

        spans.push(Span::styled(
            format!("{:^width$}", size_cell, width = ORDERBOOK_SIZE_W),
            Style::default().fg(blend_color(zebra, theme.muted, fade)),
        ));
        spans.push(Span::raw(" "));

        let mut t = if has_data && max_p > min_p && min_p.is_finite() && max_p.is_finite() {
            ((price - min_p) / (max_p - min_p)) as f32
        } else {
            0.5
        }
        .clamp(0.0, 1.0);
        // For asks, invert so the best (lowest) ask is brightest (matches bids, where best is highest).
        if is_ask {
            t = 1.0 - t;
        }
        let base = if is_ask { theme.sell } else { theme.buy };
        let price_color = if has_data {
            orderbook_price_gradient(theme, base, t)
        } else {
            zebra
        };
        spans.push(Span::styled(
            format!("{:^width$}", p, width = ORDERBOOK_PRICE_W),
            Style::default()
                .fg(blend_color(zebra, price_color, fade))
                .add_modifier(Modifier::BOLD),
        ));
        if show_usd {
            spans.push(Span::raw(" "));
            spans.push(Span::styled(
                format!("{:^width$}", usd, width = ORDERBOOK_USD_W),
                Style::default().fg(blend_color(zebra, theme.muted, fade)),
            ));
        }

        // Render row background
        let row_area = Rect {
            x: area.x,
            y: area.y + i as u16,
            width: area.width,
            height: 1,
        };
        frame.render_widget(Block::default().style(Style::default().bg(zebra)), row_area);

        lines.push(Line::from(spans));
    }

    let para = Paragraph::new(lines).style(Style::default().bg(theme.bg));
    frame.render_widget(para, text_area);
}

fn orderbook_price_gradient(theme: &Theme, base: Color, t: f32) -> Color {
    // Stick to the same buy/sell hues; vary only intensity via theme fg/bg.
    // Higher price => lighter; lower price => darker.
    let t = t.clamp(0.0, 1.0);
    let c = blend_color(base, theme.bg, 0.70 * (1.0 - t));
    blend_color(c, theme.fg, 0.10 * t)
}

fn render_spread_line(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    show_usd: bool,
) {
    let best_ask = state.asks.first().map(|l| l.price);
    let best_bid = state.bids.first().map(|l| l.price);

    let (mid_s, spr_s, bps_s) = match (best_bid, best_ask) {
        (Some(b), Some(a)) if a > 0.0 && b > 0.0 => {
            let mid = (a + b) / 2.0;
            let spr = a - b;
            let bps = if mid > 0.0 {
                (spr / mid) * 10_000.0
            } else {
                0.0
            };
            (fmt_price(mid), fmt_price(spr), format!("{:>4.1}", bps))
        }
        _ => (String::new(), String::new(), String::new()),
    };

    let text_width = if show_usd {
        (ORDERBOOK_SIZE_W + ORDERBOOK_GAP_W + ORDERBOOK_PRICE_W + ORDERBOOK_GAP_W + ORDERBOOK_USD_W)
            as u16
    } else {
        (ORDERBOOK_SIZE_W + ORDERBOOK_GAP_W + ORDERBOOK_PRICE_W) as u16
    };
    let text_area = centered_h(area, text_width);

    frame.render_widget(
        Block::default().style(Style::default().bg(Color::Rgb(18, 24, 36))),
        area,
    );

    let left = if mid_s.is_empty() {
        "mid".to_string()
    } else {
        format!("mid {mid_s}")
    };
    let right = if spr_s.is_empty() {
        "spr".to_string()
    } else {
        format!("spr {spr_s} {bps_s}")
    };

    let line = Line::from(vec![
        Span::styled(
            format!("{:^width$}", left, width = ORDERBOOK_SIZE_W),
            Style::default().fg(theme.muted),
        ),
        Span::raw(" "),
        Span::styled(
            format!("{:^width$}", right, width = ORDERBOOK_PRICE_W),
            Style::default().fg(theme.accent),
        ),
        Span::raw(if show_usd { " " } else { "" }),
        Span::styled(
            if show_usd {
                format!("{:^width$}", "", width = ORDERBOOK_USD_W)
            } else {
                String::new()
            },
            Style::default().fg(theme.muted),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(Color::Rgb(18, 24, 36)).fg(theme.fg)),
        text_area,
    );
}

fn render_tape(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Trades", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let show_usd = inner.width >= TAPE_TEXT_W_USD;
    let text_width = if show_usd {
        TAPE_TEXT_W_USD
    } else {
        TAPE_TEXT_W
    };

    if inner.height >= 1 {
        let header = Line::from(vec![
            Span::styled(
                format!("{:<width$}", "TIME", width = TAPE_TIME_W),
                Style::default().fg(theme.muted),
            ),
            Span::raw(" "),
            Span::styled(
                format!("{:<width$}", "SIDE", width = TAPE_SIDE_W),
                Style::default().fg(theme.muted),
            ),
            Span::raw(" "),
            Span::styled(
                format!("{:>width$}", "PRICE", width = TAPE_PRICE_W),
                Style::default().fg(theme.muted),
            ),
            Span::raw(" "),
            Span::styled(
                format!(
                    "{:>width$}",
                    if show_usd { "SIZE" } else { "SIZE · USD" },
                    width = TAPE_SIZE_W
                ),
                Style::default().fg(theme.muted),
            ),
            Span::raw(if show_usd { " " } else { "" }),
            Span::styled(
                if show_usd {
                    format!("{:>width$}", "USD", width = TAPE_USD_W)
                } else {
                    String::new()
                },
                Style::default().fg(theme.muted),
            ),
        ]);
        let header_area = Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: 1,
        };
        let header_text_area = centered_h(header_area, text_width);
        frame.render_widget(
            Block::default().style(Style::default().bg(Color::Rgb(18, 24, 36))),
            header_area,
        );
        frame.render_widget(
            Paragraph::new(header).style(Style::default().bg(Color::Rgb(18, 24, 36))),
            header_text_area,
        );
    }

    let mut lines = Vec::new();
    let max = inner.height.saturating_sub(1) as usize;

    let blink_on = flash_once(state.last_trade_flash, Duration::from_millis(320));

    for (idx, (t, received_at)) in state
        .trades
        .iter()
        .rev()
        .zip(state.trade_received_at.iter().rev())
        .take(max)
        .enumerate()
    {
        let side = match t.side {
            Side::Buy => ("BUY", theme.buy),
            Side::Sell => ("SELL", theme.sell),
        };

        let highlight = blink_on && idx == 0;
        let highlight_bg = blend_color(theme.bg, side.1, 0.22);
        let row_bg = if highlight { highlight_bg } else { theme.bg };
        let line_style = if highlight {
            Style::default().bg(highlight_bg)
        } else {
            Style::default()
        };
        let delay = Duration::from_millis((idx as u64).saturating_mul(20));
        let age = received_at.elapsed().saturating_sub(delay);
        let fade = fade01(age, Duration::from_millis(260));

        let usd = fmt_usd_value(t.price, t.size);
        let size_s = fmt_qty(t.size);
        let size_cell = if show_usd {
            size_s
        } else {
            fit_to_width(format!("{size_s} {usd}"), TAPE_SIZE_W)
        };

        let line = Line::from(vec![
            Span::styled(
                format!("{:<width$}", fmt_trade_time(&t.ts), width = TAPE_TIME_W),
                Style::default().fg(blend_color(row_bg, theme.muted, fade)),
            ),
            Span::raw(" "),
            Span::styled(
                format!("{:<width$}", side.0, width = TAPE_SIDE_W),
                Style::default().fg(blend_color(row_bg, side.1, fade)),
            ),
            Span::raw(" "),
            Span::styled(
                format!("{:>width$}", fmt_price(t.price), width = TAPE_PRICE_W),
                Style::default()
                    .fg(blend_color(row_bg, theme.fg, fade))
                    .add_modifier(if highlight {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::raw(" "),
            Span::styled(
                format!("{:>width$}", size_cell, width = TAPE_SIZE_W),
                Style::default().fg(blend_color(row_bg, theme.muted, fade)),
            ),
            Span::raw(if show_usd { " " } else { "" }),
            Span::styled(
                if show_usd {
                    format!("{:>width$}", usd, width = TAPE_USD_W)
                } else {
                    String::new()
                },
                Style::default().fg(blend_color(row_bg, theme.muted, fade)),
            ),
        ])
        .style(line_style);
        lines.push(line);
    }

    let list_area = Rect {
        x: inner.x,
        y: inner.y.saturating_add(1),
        width: inner.width,
        height: inner.height.saturating_sub(1),
    };
    let list_text_area = centered_h(list_area, text_width);
    let para = Paragraph::new(lines).style(Style::default().bg(theme.bg));
    frame.render_widget(para, list_text_area);
}

fn render_footer(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let key_primary = Style::default()
        .fg(theme.bg)
        .bg(theme.accent)
        .add_modifier(Modifier::BOLD);
    let key_alt = Style::default()
        .fg(theme.bg)
        .bg(theme.accent2)
        .add_modifier(Modifier::BOLD);

    let left = Line::from(vec![
        Span::styled(" q ", key_primary),
        Span::styled("quit  ", theme.footer),
        Span::styled(" j/k ", key_alt),
        Span::styled("move  ", theme.footer),
        Span::styled(" r ", key_primary),
        Span::styled("refresh  ", theme.footer),
    ]);

    let is_live = state.status.eq_ignore_ascii_case("live");
    let right = if is_live {
        Line::from(vec![
            Span::styled("status: ", Style::default().fg(theme.muted)),
            Span::styled(
                "LIVE",
                Style::default()
                    .fg(theme.bg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
        ])
    } else {
        Line::from(vec![Span::styled(
            format!("status: {}", state.status),
            Style::default().fg(theme.muted),
        )])
    };

    // split footer into two halves
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

    frame.render_widget(
        Paragraph::new(left).style(Style::default().bg(theme.bg)),
        cols[0],
    );
    frame.render_widget(
        Paragraph::new(right)
            .alignment(Alignment::Right)
            .style(Style::default().bg(theme.bg)),
        cols[1],
    );
}

fn flash_once(when: Option<Instant>, window: Duration) -> bool {
    let Some(t) = when else {
        return false;
    };
    t.elapsed() <= window
}

fn blend_color(a: Color, b: Color, t: f32) -> Color {
    let (r1, g1, b1) = rgb(a);
    let (r2, g2, b2) = rgb(b);
    Color::Rgb(lerp(r1, r2, t), lerp(g1, g2, t), lerp(b1, b2, t))
}

fn selected_market<'a>(state: &'a AppState, ui: &UiState) -> Option<&'a crate::models::Market> {
    let idx = ui.markets.selected().unwrap_or(0);
    state.markets.get(idx)
}

fn depth_sum(levels: &[crate::models::BookLevel], n: usize) -> f64 {
    levels.iter().take(n).map(|l| l.size).sum()
}

fn depth_series(levels: &[crate::models::BookLevel], max_levels: usize) -> Vec<f64> {
    let mut out = Vec::new();
    let mut total = 0.0;
    for lvl in levels.iter().take(max_levels) {
        if lvl.size > 0.0 {
            total += lvl.size;
        }
        out.push(total);
    }
    out
}

fn trade_stats(state: &AppState, max: usize) -> (usize, usize, f64, f64) {
    let mut buy_count = 0;
    let mut sell_count = 0;
    let mut buy_vol = 0.0;
    let mut sell_vol = 0.0;

    for t in state.trades.iter().rev().take(max) {
        match t.side {
            Side::Buy => {
                buy_count += 1;
                buy_vol += t.size;
            }
            Side::Sell => {
                sell_count += 1;
                sell_vol += t.size;
            }
        }
    }

    (buy_count, sell_count, buy_vol, sell_vol)
}

fn price_stats(prices: &[f64]) -> (f64, f64, f64, f64) {
    if prices.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }

    let first = prices[0];
    let last = *prices.last().unwrap_or(&first);
    let mut min = f64::MAX;
    let mut max = f64::MIN;
    for p in prices {
        min = min.min(*p);
        max = max.max(*p);
    }
    (first, last, min, max)
}

fn bucketed_trade_prices(state: &AppState, bucket_secs: i64, max_points: usize) -> Vec<f64> {
    if bucket_secs <= 0 || max_points == 0 {
        return Vec::new();
    }

    let mut samples: Vec<(DateTime<Local>, f64)> = state
        .trades
        .iter()
        .filter_map(|t| {
            if t.price <= 0.0 {
                return None;
            }
            let dt = parse_trade_time(&t.ts)?;
            Some((dt, t.price))
        })
        .collect();

    if samples.is_empty() {
        return Vec::new();
    }

    samples.sort_by_key(|(dt, _)| *dt);
    let last_dt = samples.last().unwrap().0;
    let window_secs = (max_points as i64).saturating_mul(bucket_secs);
    let start = last_dt - chrono::Duration::seconds(window_secs);

    let mut idx = 0;
    while idx < samples.len() && samples[idx].0 < start {
        idx += 1;
    }

    let mut out = Vec::with_capacity(max_points);
    let mut last_price = samples[0].1;
    for b in 0..max_points {
        let bucket_start = start + chrono::Duration::seconds(b as i64 * bucket_secs);
        let bucket_end = bucket_start + chrono::Duration::seconds(bucket_secs);
        let mut bucket_vals = Vec::new();

        while idx < samples.len() && samples[idx].0 < bucket_end {
            bucket_vals.push(samples[idx].1);
            last_price = samples[idx].1;
            idx += 1;
        }

        let value = if bucket_vals.is_empty() {
            last_price
        } else {
            bucket_vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
            bucket_vals[bucket_vals.len() / 2]
        };
        out.push(value);
    }

    out
}

fn trade_side_stats_in_last_secs(state: &AppState, secs: i64) -> Option<(f64, f64, usize)> {
    let now = Local::now();
    let mut buy = 0.0;
    let mut sell = 0.0;
    let mut count = 0;
    let mut parsed = 0;
    for t in state.trades.iter().rev() {
        let Some(dt) = parse_trade_time(&t.ts) else {
            continue;
        };
        parsed += 1;
        let age = now.signed_duration_since(dt).num_seconds();
        if age < 0 {
            continue;
        }
        if age <= secs {
            count += 1;
            match t.side {
                Side::Buy => buy += t.size,
                Side::Sell => sell += t.size,
            }
        } else {
            break;
        }
    }
    if parsed == 0 {
        None
    } else {
        Some((buy, sell, count))
    }
}

fn fmt_trade_time(ts: &str) -> String {
    if let Some(dt) = parse_trade_time(ts) {
        return dt.format("%H:%M:%S").to_string();
    }

    ts.chars().take(8).collect()
}

fn parse_trade_time(ts: &str) -> Option<DateTime<Local>> {
    let trimmed = ts.trim();
    if trimmed.is_empty() || trimmed == "-" {
        return None;
    }

    if let Ok(n) = trimmed.parse::<i64>() {
        let digits = trimmed.trim_start_matches('-').len();
        return epoch_to_local(n, digits);
    }

    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.with_timezone(&Local));
    }

    for fmt in ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f"] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            if let Some(dt) = local_from_naive(ndt) {
                return Some(dt);
            }
        }
    }

    None
}

fn epoch_to_local(ts: i64, digits: usize) -> Option<DateTime<Local>> {
    let (secs, nanos) = match digits {
        0..=10 => (ts, 0),
        11..=13 => {
            let secs = ts.div_euclid(1_000);
            let ms = ts.rem_euclid(1_000) as u32;
            (secs, ms * 1_000_000)
        }
        14..=16 => {
            let secs = ts.div_euclid(1_000_000);
            let micros = ts.rem_euclid(1_000_000) as u32;
            (secs, micros * 1_000)
        }
        _ => {
            let secs = ts.div_euclid(1_000_000_000);
            let nanos = ts.rem_euclid(1_000_000_000) as u32;
            (secs, nanos)
        }
    };

    match Local.timestamp_opt(secs, nanos) {
        LocalResult::Single(dt) => Some(dt),
        LocalResult::Ambiguous(dt, _) => Some(dt),
        LocalResult::None => None,
    }
}

fn local_from_naive(ndt: NaiveDateTime) -> Option<DateTime<Local>> {
    match Local.from_local_datetime(&ndt) {
        LocalResult::Single(dt) => Some(dt),
        LocalResult::Ambiguous(dt, _) => Some(dt),
        LocalResult::None => None,
    }
}

fn fmt_price(x: f64) -> String {
    format!("{:.*}", PRICE_DECIMALS, x / DISPLAY_SCALE)
}

fn fmt_size(x: f64) -> String {
    fmt_num(x)
}

fn fmt_qty(x: f64) -> String {
    fmt_with_commas(x / DISPLAY_SCALE, NUM_DECIMALS)
}

fn fmt_usd_value(price: f64, size: f64) -> String {
    let p = price / DISPLAY_SCALE;
    let q = size / DISPLAY_SCALE;
    fmt_usd(p * q)
}

fn fmt_num(x: f64) -> String {
    format!("{:.*}", NUM_DECIMALS, x / DISPLAY_SCALE)
}

fn fmt_usd(v: f64) -> String {
    if !v.is_finite() {
        return "-".to_string();
    }
    let sign = if v < 0.0 { "-" } else { "" };
    let a = v.abs();

    let s = if a >= 1_000_000_000_000.0 {
        format!("{:.2}T", a / 1_000_000_000_000.0)
    } else if a >= 1_000_000_000.0 {
        format!("{:.2}B", a / 1_000_000_000.0)
    } else if a >= 1_000_000.0 {
        format!("{:.2}M", a / 1_000_000.0)
    } else if a >= 1_000.0 {
        format!("{:.2}k", a / 1_000.0)
    } else {
        fmt_with_commas(a, 2)
    };

    format!("{sign}${s}")
}

fn fmt_with_commas(v: f64, decimals: usize) -> String {
    if !v.is_finite() {
        return "-".to_string();
    }
    let v = v.abs();
    let s = format!("{:.*}", decimals, v);
    let (int_part, frac_part) = match s.split_once('.') {
        Some((a, b)) => (a, b),
        None => (s.as_str(), ""),
    };

    let mut out_int = String::with_capacity(int_part.len() + int_part.len() / 3);
    for (i, ch) in int_part.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out_int.push(',');
        }
        out_int.push(ch);
    }
    let out_int: String = out_int.chars().rev().collect();

    if decimals == 0 {
        return out_int;
    }

    let mut out = String::with_capacity(out_int.len() + 1 + frac_part.len());
    out.push_str(&out_int);
    out.push('.');
    out.push_str(frac_part);
    out
}

fn fit_to_width(mut s: String, width: usize) -> String {
    if s.len() > width {
        s.truncate(width);
    }
    s
}

fn o2_trade_url(symbol: &str) -> String {
    let sym = symbol
        .trim()
        .replace('-', "_")
        .replace('/', "_")
        .replace(' ', "")
        .to_ascii_uppercase();
    if sym.is_empty() {
        String::new()
    } else {
        format!("https://trade.o2.app/?symbol={sym}")
    }
}
