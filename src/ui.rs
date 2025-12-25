use std::{
    cmp::Ordering,
    time::{Duration, Instant},
};

use crate::{
    app::{AppState, UiState, ViewMode},
    config::{DEPTH_LEVELS, DISPLAY_SCALE, NUM_DECIMALS, PRICE_DECIMALS},
    models::{Side, Trade},
    theme::Theme,
};
use chrono::{DateTime, Local, LocalResult, NaiveDateTime, TimeZone};
use ratatui::{Frame, layout::Layout, text::Span};
use ratatui::{prelude::*, widgets::*};

const FLOW_TABLE_ROWS: u16 = 9;
const FLOW_PANEL_HEIGHT: u16 = 2 + 1 + FLOW_TABLE_ROWS;

pub fn draw(
    frame: &mut Frame,
    state: &mut AppState,
    ui: &mut UiState,
    theme: &Theme,
    view: ViewMode,
) {
    // background fill
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.bg)),
        frame.area(),
    );

    match view {
        ViewMode::Main => draw_main(frame, state, ui, theme, view),
        ViewMode::Widgets => draw_widgets(frame, state, ui, theme, view),
    }
}

fn draw_main(
    frame: &mut Frame,
    state: &mut AppState,
    ui: &mut UiState,
    theme: &Theme,
    view: ViewMode,
) {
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
            Constraint::Percentage(30),
            Constraint::Percentage(40),
            Constraint::Percentage(30),
        ])
        .split(main);

    let left_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(10),
            Constraint::Length(6),
            Constraint::Length(4),
            Constraint::Min(8),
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

    render_footer(frame, footer, state, theme, view);
}

fn draw_widgets(
    frame: &mut Frame,
    state: &mut AppState,
    ui: &mut UiState,
    theme: &Theme,
    view: ViewMode,
) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(frame.area());

    render_gradient_bar(frame, outer[0], theme);

    let body = outer[1];
    let footer = outer[2];

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(body);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(cols[0]);
    let mid = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(cols[1]);
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(cols[2]);

    render_widget_spread_vol(frame, left[0], state, theme);
    render_widget_pressure(frame, left[1], state, theme);
    render_widget_mini_tape(frame, left[2], state, theme);

    render_widget_ema_trend(frame, mid[0], state, theme);
    render_widget_trade_histogram(frame, mid[1], state, theme);
    render_widget_micro_chart(frame, mid[2], state, theme);

    render_widget_imbalance(frame, right[0], state, theme);
    render_widget_orderbook_delta(frame, right[1], state, theme);
    render_widget_price_ladder(frame, right[2], state, theme);

    render_footer(frame, footer, state, theme, view);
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
    let inner = block.inner(area);
    frame.render_widget(block, area);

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

    // small hint row inside the panel (top-right vibe)
    if inner.height >= 2 {
        let hint = Paragraph::new(Line::from(vec![
            Span::styled("j/k", Style::default().fg(theme.muted)),
            Span::raw(" move  "),
            Span::styled("r", Style::default().fg(theme.muted)),
            Span::raw(" refresh  "),
            Span::styled("t", Style::default().fg(theme.muted)),
            Span::raw(" widgets"),
        ]))
        .alignment(Alignment::Right)
        .style(theme.dim);

        let hint_area = Rect {
            x: inner.x,
            y: inner.y + inner.height - 1,
            width: inner.width,
            height: 1,
        };
        frame.render_widget(hint, hint_area);
    }
}

fn render_stats(frame: &mut Frame, area: Rect, state: &AppState, ui: &UiState, theme: &Theme) {
    let block = panel("Market Stats", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 3 {
        return;
    }

    let selected = selected_market(state, ui);
    let sym = selected
        .map(|m| m.symbol.clone())
        .unwrap_or_else(|| "-".to_string());
    let last = selected
        .map(|m| fmt_price(m.last))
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
    let value_style = Style::default().fg(theme.fg);
    let buy_style = Style::default().fg(theme.buy);
    let sell_style = Style::default().fg(theme.sell);
    let accent_style = Style::default().fg(theme.accent);

    let header = Row::new(vec![
        Cell::from("Metric").style(label_style),
        Cell::from("Value").style(label_style),
    ])
    .style(Style::default().bg(Color::Rgb(18, 24, 36)));

    let mut rows = Vec::new();
    rows.push(Row::new(vec![
        Cell::from("Symbol").style(label_style),
        Cell::from(sym).style(value_style.add_modifier(Modifier::BOLD)),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Last").style(label_style),
        Cell::from(last).style(value_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Change").style(label_style),
        Cell::from(format!("{:+.2}%", change)).style(Style::default().fg(change_style)),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Bid").style(label_style),
        Cell::from(bid_s).style(buy_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Ask").style(label_style),
        Cell::from(ask_s).style(sell_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Mid").style(label_style),
        Cell::from(mid_s).style(value_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Spread").style(label_style),
        Cell::from(spr_s).style(accent_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Spread bps").style(label_style),
        Cell::from(
            spr_bps
                .map(|v| format!("{:.1}", v))
                .unwrap_or_else(|| "-".to_string()),
        )
        .style(label_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("D5 bid").style(label_style),
        Cell::from(fmt_size(bid_depth)).style(buy_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("D5 ask").style(label_style),
        Cell::from(fmt_size(ask_depth)).style(sell_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Last trade").style(label_style),
        Cell::from(
            last_trade
                .map(|t| fmt_price(t.price))
                .unwrap_or_else(|| "-".to_string()),
        )
        .style(value_style),
    ]));
    rows.push(Row::new(vec![
        Cell::from("Last time").style(label_style),
        Cell::from(
            last_trade
                .map(|t| fmt_trade_time(&t.ts))
                .unwrap_or_else(|| "-".to_string()),
        )
        .style(label_style),
    ]));

    let table = Table::new(rows, [Constraint::Length(12), Constraint::Min(8)])
        .header(header)
        .column_spacing(1)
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

fn render_widget_spread_vol(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Spread & Vol", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 1 {
        return;
    }

    let (best_bid, best_ask) = best_bid_ask(state);
    let (spread, spread_bps) = match (best_bid, best_ask) {
        (Some(b), Some(a)) if a > 0.0 && b > 0.0 => {
            let spread = a - b;
            let mid = (a + b) / 2.0;
            let bps = if mid > 0.0 {
                (spread / mid) * 10_000.0
            } else {
                0.0
            };
            (Some(spread), Some(bps))
        }
        _ => (None, None),
    };

    let prices = trade_prices(state, 30);
    let vol_bps = trade_volatility_bps(&prices);

    let Some(spread_bps) = spread_bps else {
        let empty = Paragraph::new("No spread")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    };
    let vol_bps = vol_bps.unwrap_or(0.0);
    let max_bps = spread_bps.max(vol_bps).max(1.0);

    if inner.height == 1 {
        let line = Line::from(vec![
            Span::styled("spr ", Style::default().fg(theme.muted)),
            Span::styled(format!("{:.1}", spread_bps), Style::default().fg(theme.fg)),
            Span::raw("  "),
            Span::styled("vol ", Style::default().fg(theme.muted)),
            Span::styled(format!("{:.1}", vol_bps), Style::default().fg(theme.accent)),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(theme.bg)),
            inner,
        );
        return;
    }

    let rows = if inner.height >= 3 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(inner)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(1)])
            .split(inner)
    };

    let header = Line::from(vec![
        Span::styled("Spread ", Style::default().fg(theme.muted)),
        Span::styled(
            spread.map(fmt_price).unwrap_or_else(|| "-".to_string()),
            Style::default().fg(theme.fg),
        ),
    ]);
    let gauge_spread = Gauge::default()
        .ratio(spread_bps / max_bps)
        .label(format!("spr {:.1} bps", spread_bps))
        .gauge_style(Style::default().fg(theme.accent).bg(Color::Rgb(18, 24, 36)))
        .style(Style::default().fg(theme.muted));
    let gauge_vol = Gauge::default()
        .ratio(vol_bps / max_bps)
        .label(format!("vol {:.1} bps", vol_bps))
        .gauge_style(
            Style::default()
                .fg(theme.accent2)
                .bg(Color::Rgb(18, 24, 36)),
        )
        .style(Style::default().fg(theme.muted));

    if rows.len() == 3 {
        frame.render_widget(
            Paragraph::new(header).style(Style::default().bg(theme.bg)),
            rows[0],
        );
        frame.render_widget(gauge_spread, rows[1]);
        frame.render_widget(gauge_vol, rows[2]);
    } else {
        frame.render_widget(gauge_spread, rows[0]);
        frame.render_widget(gauge_vol, rows[1]);
    }
}

fn render_widget_tape_speed(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Tape Speed", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 1 {
        return;
    }

    let last_60 = trades_in_last_secs(state, 60);
    let last_10 = trades_in_last_secs(state, 10);
    let last_ts = state
        .trades
        .back()
        .map(|t| fmt_trade_time(&t.ts))
        .unwrap_or_else(|| "-".to_string());

    let Some(count_60) = last_60 else {
        let empty = Paragraph::new("No timestamps")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    };
    let count_10 = last_10.unwrap_or(0);
    let max_count = count_60.max(count_10).max(1) as f64;
    let ratio_60 = count_60 as f64 / max_count;
    let ratio_10 = count_10 as f64 / max_count;

    if inner.height == 1 {
        let line = Line::from(vec![
            Span::styled("1m ", Style::default().fg(theme.muted)),
            Span::styled(count_60.to_string(), Style::default().fg(theme.fg)),
            Span::raw("  "),
            Span::styled("10s ", Style::default().fg(theme.muted)),
            Span::styled(count_10.to_string(), Style::default().fg(theme.fg)),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(theme.bg)),
            inner,
        );
        return;
    }

    let rows = if inner.height >= 3 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(inner)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(1)])
            .split(inner)
    };

    let header = Paragraph::new(Line::from(vec![
        Span::styled("Last ", Style::default().fg(theme.muted)),
        Span::styled(last_ts, Style::default().fg(theme.muted)),
    ]))
    .style(Style::default().bg(theme.bg));

    let gauge_60 = Gauge::default()
        .ratio(ratio_60)
        .label(format!("1m {:>3}", count_60))
        .gauge_style(Style::default().fg(theme.accent).bg(Color::Rgb(18, 24, 36)))
        .style(Style::default().fg(theme.muted));
    let gauge_10 = Gauge::default()
        .ratio(ratio_10)
        .label(format!("10s {:>3}", count_10))
        .gauge_style(
            Style::default()
                .fg(theme.accent2)
                .bg(Color::Rgb(18, 24, 36)),
        )
        .style(Style::default().fg(theme.muted));

    if rows.len() == 3 {
        frame.render_widget(header, rows[0]);
        frame.render_widget(gauge_60, rows[1]);
        frame.render_widget(gauge_10, rows[2]);
    } else {
        frame.render_widget(gauge_60, rows[0]);
        frame.render_widget(gauge_10, rows[1]);
    }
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

fn render_widget_ema_trend(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("EMA Trend", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 {
        return;
    }

    let series = bucketed_trade_prices(state, 1, inner.width as usize);
    if series.len() < 2 {
        let empty = Paragraph::new("No trades")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    }

    let points: Vec<(f64, f64)> = series
        .iter()
        .enumerate()
        .map(|(i, v)| (i as f64, *v))
        .collect();
    let (first, last, min, max) = price_stats(&series);
    let pad_y = (max - min).abs().max(1.0) * 0.05;
    let y_bounds = [min - pad_y, max + pad_y];
    let x_bounds = [0.0, (points.len().saturating_sub(1)) as f64];

    let rows = if inner.height >= 4 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(2), Constraint::Length(1)])
            .split(inner)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(1)])
            .split(inner)
    };

    let dataset = vec![
        Dataset::default()
            .name("EMA")
            .marker(symbols::Marker::Braille)
            .style(Style::default().fg(theme.accent))
            .graph_type(GraphType::Line)
            .data(&points),
    ];

    let chart = Chart::new(dataset)
        .style(Style::default().bg(theme.bg))
        .x_axis(
            Axis::default()
                .bounds(x_bounds)
                .style(Style::default().fg(theme.muted)),
        )
        .y_axis(
            Axis::default()
                .bounds(y_bounds)
                .style(Style::default().fg(theme.muted))
                .labels(vec![
                    Span::styled(fmt_price(y_bounds[0]), Style::default().fg(theme.muted)),
                    Span::styled(fmt_price(y_bounds[1]), Style::default().fg(theme.muted)),
                ]),
        );

    frame.render_widget(chart, rows[0]);

    let change = if first > 0.0 {
        Some(((last - first) / first) * 100.0)
    } else {
        None
    };
    let change_style = match change {
        Some(v) if v >= 0.0 => theme.buy,
        Some(_) => theme.sell,
        None => theme.muted,
    };
    let label = Line::from(vec![
        Span::styled("EMA ", Style::default().fg(theme.muted)),
        Span::styled(fmt_price(last), Style::default().fg(theme.fg)),
        Span::raw("  "),
        Span::styled("Chg ", Style::default().fg(theme.muted)),
        Span::styled(
            change
                .map(|v| format!("{:+.2}%", v))
                .unwrap_or_else(|| "-".to_string()),
            Style::default().fg(change_style),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(label).style(Style::default().bg(theme.bg)),
        rows[1],
    );
}

fn render_widget_micro_chart(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Micro Chart", theme);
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
    let data = sparkline_from_series(&series, 8);
    let spark = Sparkline::default()
        .data(&data)
        .style(Style::default().fg(theme.accent));

    if inner.height == 1 {
        frame.render_widget(spark, inner);
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    frame.render_widget(spark, rows[0]);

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
                .map(|v| format!("{:+.2}%", v))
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
    ]);
    frame.render_widget(
        Paragraph::new(label).style(Style::default().bg(theme.bg)),
        rows[1],
    );
}

fn render_widget_trade_histogram(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Trade Size Histogram", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 {
        return;
    }

    let trades: Vec<Trade> = state.trades.iter().rev().take(80).cloned().collect();
    let Some([s, m, l, xl]) = size_buckets(&trades) else {
        let empty = Paragraph::new("No trade sizes")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    };

    let max = s.max(m).max(l).max(xl).max(1) as u64;
    let bars = vec![
        Bar::default()
            .value(s as u64)
            .label(Line::from("S"))
            .text_value(format!("{s}"))
            .style(Style::default().fg(theme.accent)),
        Bar::default()
            .value(m as u64)
            .label(Line::from("M"))
            .text_value(format!("{m}"))
            .style(Style::default().fg(theme.accent)),
        Bar::default()
            .value(l as u64)
            .label(Line::from("L"))
            .text_value(format!("{l}"))
            .style(Style::default().fg(theme.accent2)),
        Bar::default()
            .value(xl as u64)
            .label(Line::from("XL"))
            .text_value(format!("{xl}"))
            .style(Style::default().fg(theme.accent2)),
    ];

    let chart = BarChart::default()
        .data(BarGroup::default().bars(&bars))
        .max(max)
        .bar_width(3)
        .bar_gap(1)
        .value_style(Style::default().fg(theme.bg))
        .label_style(Style::default().fg(theme.muted))
        .style(Style::default().bg(theme.bg));

    frame.render_widget(chart, inner);
}

fn render_widget_price_ladder(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Price Ladder", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 {
        return;
    }

    let prices = trade_prices(state, 80);
    if prices.is_empty() {
        let empty = Paragraph::new("No trades")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    }

    let (_first, last, min, max) = price_stats(&prices);
    let row_count = inner.height.min(6) as usize;
    let row_count = row_count.max(2);
    let step = if row_count > 1 && max > min {
        (max - min) / (row_count as f64 - 1.0)
    } else {
        0.0
    };

    let mut selected = 0usize;
    if step > 0.0 {
        let idx = ((max - last) / step).round() as i64;
        selected = idx.clamp(0, row_count as i64 - 1) as usize;
    }

    let mut lines = Vec::with_capacity(row_count);
    for i in 0..row_count {
        let price = if step > 0.0 {
            max - step * i as f64
        } else {
            last
        };
        let marker = if i == selected { "▶" } else { " " };
        let line = Line::from(vec![
            Span::styled(marker, Style::default().fg(theme.accent)),
            Span::raw(" "),
            Span::styled(fmt_price(price), Style::default().fg(theme.fg)),
        ]);
        lines.push(line);
    }

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(theme.bg)),
        inner,
    );
}

fn render_widget_mini_tape(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Mini Tape", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 1 {
        return;
    }

    let max = inner.height.min(6) as usize;
    let mut lines = Vec::new();
    let mut prev: Option<f64> = None;

    for t in state.trades.iter().rev().take(max).rev() {
        let arrow = match prev {
            Some(p) if t.price > p => "↑",
            Some(p) if t.price < p => "↓",
            Some(_) => "→",
            None => "•",
        };
        let color = if t.price >= prev.unwrap_or(t.price) {
            theme.buy
        } else {
            theme.sell
        };
        let time = fmt_trade_time(&t.ts);

        lines.push(Line::from(vec![
            Span::styled(format!("{time:<8}"), Style::default().fg(theme.muted)),
            Span::raw(" "),
            Span::styled(arrow, Style::default().fg(color)),
            Span::raw(" "),
            Span::styled(fmt_price(t.price), Style::default().fg(theme.fg)),
        ]));
        prev = Some(t.price);
    }

    if lines.is_empty() {
        let empty = Paragraph::new("No trades")
            .style(theme.dim)
            .alignment(Alignment::Center);
        frame.render_widget(empty, inner);
        return;
    }

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(theme.bg)),
        inner,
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

fn render_widget_imbalance(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Top Imbalance", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 {
        return;
    }

    let bid = depth_sum(&state.bids, 5);
    let ask = depth_sum(&state.asks, 5);
    let total = bid + ask;
    let ratio = if total > 0.0 { bid / total } else { 0.5 };
    let label = format!("B {:.0}%  A {:.0}%", ratio * 100.0, (1.0 - ratio) * 100.0);

    if inner.height == 1 {
        let gauge = Gauge::default()
            .ratio(ratio)
            .label(label)
            .gauge_style(Style::default().fg(theme.accent).bg(Color::Rgb(18, 24, 36)))
            .style(Style::default().fg(theme.muted));
        frame.render_widget(gauge, inner);
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    let header = Line::from(vec![
        Span::styled("Bid ", Style::default().fg(theme.muted)),
        Span::styled(fmt_size(bid), Style::default().fg(theme.buy)),
        Span::raw("  "),
        Span::styled("Ask ", Style::default().fg(theme.muted)),
        Span::styled(fmt_size(ask), Style::default().fg(theme.sell)),
    ]);
    frame.render_widget(
        Paragraph::new(header).style(Style::default().bg(theme.bg)),
        rows[0],
    );

    let gauge = Gauge::default()
        .ratio(ratio)
        .label(label)
        .gauge_style(Style::default().fg(theme.accent).bg(Color::Rgb(18, 24, 36)))
        .style(Style::default().fg(theme.muted));
    frame.render_widget(gauge, rows[1]);
}

fn render_widget_orderbook_delta(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Depth Delta", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let current_bid = depth_sum(&state.bids, 5);
    let current_ask = depth_sum(&state.asks, 5);
    let delta_bid = state.last_depth_bid.map(|prev| current_bid - prev);
    let delta_ask = state.last_depth_ask.map(|prev| current_ask - prev);

    if inner.height < 1 {
        return;
    }

    let has_prev = state.last_depth_bid.is_some() || state.last_depth_ask.is_some();
    let delta_bid = delta_bid.unwrap_or(0.0);
    let delta_ask = delta_ask.unwrap_or(0.0);
    let abs_max = delta_bid.abs().max(delta_ask.abs()).max(1.0);

    let bid_label = if has_prev {
        fmt_num_signed(delta_bid)
    } else {
        "-".to_string()
    };
    let ask_label = if has_prev {
        fmt_num_signed(delta_ask)
    } else {
        "-".to_string()
    };

    if inner.height == 1 {
        let line = Line::from(vec![
            Span::styled("ΔB ", Style::default().fg(theme.muted)),
            Span::styled(bid_label, Style::default().fg(theme.buy)),
            Span::raw("  "),
            Span::styled("ΔA ", Style::default().fg(theme.muted)),
            Span::styled(ask_label, Style::default().fg(theme.sell)),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(theme.bg)),
            inner,
        );
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    let bid_style = if delta_bid >= 0.0 {
        Style::default().fg(theme.buy)
    } else {
        Style::default().fg(theme.sell)
    };
    let ask_style = if delta_ask >= 0.0 {
        Style::default().fg(theme.buy)
    } else {
        Style::default().fg(theme.sell)
    };

    let gauge_bid = Gauge::default()
        .ratio((delta_bid.abs() / abs_max).min(1.0))
        .label(format!("ΔBid {bid_label}"))
        .gauge_style(bid_style.bg(Color::Rgb(18, 24, 36)))
        .style(Style::default().fg(theme.muted));
    let gauge_ask = Gauge::default()
        .ratio((delta_ask.abs() / abs_max).min(1.0))
        .label(format!("ΔAsk {ask_label}"))
        .gauge_style(ask_style.bg(Color::Rgb(18, 24, 36)))
        .style(Style::default().fg(theme.muted));

    frame.render_widget(gauge_bid, rows[0]);
    frame.render_widget(gauge_ask, rows[1]);
}

fn render_widget_ticker(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    ui: &UiState,
    theme: &Theme,
) {
    let block = panel("Ticker Badge", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 1 {
        return;
    }

    let selected = selected_market(state, ui);
    let sym = selected
        .map(|m| m.symbol.clone())
        .unwrap_or_else(|| "-".to_string());
    let last = selected
        .map(|m| fmt_price(m.last))
        .unwrap_or_else(|| "-".to_string());
    let change = selected.map(|m| m.change_24h).unwrap_or(0.0);
    let change_style = if change >= 0.0 { theme.buy } else { theme.sell };

    let (best_bid, best_ask) = best_bid_ask(state);
    let spread_bps = match (best_bid, best_ask) {
        (Some(b), Some(a)) if a > 0.0 && b > 0.0 => {
            let mid = (a + b) / 2.0;
            if mid > 0.0 {
                Some(((a - b) / mid) * 10_000.0)
            } else {
                None
            }
        }
        _ => None,
    };

    if inner.height == 1 {
        let line = Line::from(vec![
            Span::styled(sym, Style::default().fg(theme.fg)),
            Span::raw(" "),
            Span::styled(last, Style::default().fg(theme.fg)),
            Span::raw(" "),
            Span::styled(format!("{:+.2}%", change), change_style),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(theme.bg)),
            inner,
        );
        return;
    }

    let rows = if inner.height >= 3 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(inner)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(1)])
            .split(inner)
    };

    let header = Line::from(vec![
        Span::styled(sym, Style::default().fg(theme.fg)),
        Span::raw(" "),
        Span::styled(last, Style::default().fg(theme.fg)),
    ]);
    frame.render_widget(
        Paragraph::new(header).style(Style::default().bg(theme.bg)),
        rows[0],
    );

    let max_change = 10.0;
    let ratio = (change.abs() / max_change).min(1.0);
    let gauge = Gauge::default()
        .ratio(ratio)
        .label(format!("{:+.2}%", change))
        .gauge_style(Style::default().fg(change_style).bg(Color::Rgb(18, 24, 36)))
        .style(Style::default().fg(theme.muted));

    if rows.len() == 3 {
        frame.render_widget(gauge, rows[1]);
        let spr = Line::from(vec![
            Span::styled("Spr ", Style::default().fg(theme.muted)),
            Span::styled(
                spread_bps
                    .map(|v| format!("{:.1} bps", v))
                    .unwrap_or_else(|| "-".to_string()),
                Style::default().fg(theme.muted),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(spr).style(Style::default().bg(theme.bg)),
            rows[2],
        );
    } else {
        frame.render_widget(gauge, rows[1]);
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

fn render_orderbook(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Order Book", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 4 {
        return;
    }

    // compute max size for depth bars
    let max_bid = state.bids.iter().map(|l| l.size).fold(0.0, f64::max);
    let max_ask = state.asks.iter().map(|l| l.size).fold(0.0, f64::max);
    let max_size = max_bid.max(max_ask).max(1e-9);

    let header_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: 1,
    };
    let header = Line::from(vec![
        Span::styled(format!("{:>16}", "SIZE"), Style::default().fg(theme.muted)),
        Span::raw(" "),
        Span::styled(
            format!("{:>18}", "PRICE"),
            Style::default().fg(theme.accent),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(header).style(Style::default().bg(Color::Rgb(18, 24, 36))),
        header_area,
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

    let pulse_on = flash_on(
        state.last_book_flash,
        Duration::from_millis(900),
        Duration::from_millis(220),
    );
    render_book_side(frame, rows[1], &state.asks, theme, max_size, true, pulse_on);
    render_spread_line(frame, rows[2], state, theme);
    render_book_side(
        frame,
        rows[3],
        &state.bids,
        theme,
        max_size,
        false,
        pulse_on,
    );
}

fn render_book_side(
    frame: &mut Frame,
    area: Rect,
    levels: &[crate::models::BookLevel],
    theme: &Theme,
    max_size: f64,
    is_ask: bool,
    pulse_on: bool,
) {
    let mut lines = Vec::new();
    let h = area.height as usize;

    for i in 0..h {
        let lvl = levels.get(i);
        let (price, size) = if let Some(l) = lvl {
            (l.price, l.size)
        } else {
            (0.0, 0.0)
        };

        let p = fmt_price(price);
        let s = fmt_size(size);

        // depth bar (background block)
        let ratio = (size / max_size).clamp(0.0, 1.0);
        let bar_w = ((area.width as f64) * ratio).round() as u16;

        let base_bar = if is_ask {
            Color::Rgb(35, 18, 26) // subtle red tint
        } else {
            Color::Rgb(18, 30, 22) // subtle green tint
        };

        let side_color = if is_ask { theme.sell } else { theme.buy };
        let zebra = if i % 2 == 0 {
            Color::Rgb(14, 20, 32)
        } else {
            theme.bg
        };
        let row_bg = if pulse_on {
            blend_color(zebra, side_color, 0.12)
        } else {
            zebra
        };
        let bar_color = if pulse_on {
            blend_color(base_bar, side_color, 0.35)
        } else {
            base_bar
        };

        // Compose one line: [size][price] aligned; with a soft bar behind.
        // We draw the bar first as a full-width block segment, then overlay text as spans.
        // (In terminal TUIs, “gradient” == subtle background shades + consistent spacing.)
        let mut spans = Vec::new();

        spans.push(Span::styled(
            format!("{:>16}", s),
            Style::default().fg(theme.muted),
        ));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!("{:>18}", p),
            Style::default().fg(side_color).add_modifier(Modifier::BOLD),
        ));

        // Render row background + bar
        let row_area = Rect {
            x: area.x,
            y: area.y + i as u16,
            width: area.width,
            height: 1,
        };
        frame.render_widget(
            Block::default().style(Style::default().bg(row_bg)),
            row_area,
        );

        // Render bar
        if bar_w > 0 {
            let bar_area = Rect {
                x: area.x,
                y: area.y + i as u16,
                width: bar_w.min(area.width),
                height: 1,
            };
            frame.render_widget(
                Block::default().style(Style::default().bg(bar_color)),
                bar_area,
            );
        }

        lines.push(Line::from(spans));
    }

    let para = Paragraph::new(lines).style(Style::default().bg(theme.bg));
    frame.render_widget(para, area);
}

fn render_spread_line(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let best_ask = state.asks.first().map(|l| l.price);
    let best_bid = state.bids.first().map(|l| l.price);

    let (spread, mid) = match (best_bid, best_ask) {
        (Some(b), Some(a)) if a > 0.0 && b > 0.0 => (a - b, (a + b) / 2.0),
        _ => (0.0, 0.0),
    };
    let spread_bps = if mid > 0.0 {
        (spread / mid) * 10_000.0
    } else {
        0.0
    };

    let text = Line::from(vec![
        Span::styled("mid ", Style::default().fg(theme.muted)),
        Span::styled(fmt_price(mid), Style::default().fg(theme.fg)),
        Span::raw("   "),
        Span::styled("spread ", Style::default().fg(theme.muted)),
        Span::styled(fmt_price(spread), Style::default().fg(theme.accent)),
        Span::raw(" "),
        Span::styled(
            format!("({:.1} bps)", spread_bps),
            Style::default().fg(theme.muted),
        ),
    ]);

    let widget = Paragraph::new(text)
        .alignment(Alignment::Center)
        .style(Style::default().bg(Color::Rgb(18, 24, 36)).fg(theme.fg));

    frame.render_widget(widget, area);
}

fn render_tape(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel("Trades", theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height >= 1 {
        let header = Line::from(vec![
            Span::styled(format!("{:<8}", "TIME"), Style::default().fg(theme.muted)),
            Span::raw(" "),
            Span::styled(format!("{:<4}", "SIDE"), Style::default().fg(theme.muted)),
            Span::raw(" "),
            Span::styled(format!("{:>18}", "PRICE"), Style::default().fg(theme.muted)),
            Span::raw(" "),
            Span::styled(format!("{:>16}", "SIZE"), Style::default().fg(theme.muted)),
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

    let mut lines = Vec::new();
    let max = inner.height.saturating_sub(1) as usize;

    let blink_on = flash_once(state.last_trade_flash, Duration::from_millis(320));

    for (idx, t) in state.trades.iter().rev().take(max).enumerate() {
        let side = match t.side {
            Side::Buy => ("BUY", theme.buy),
            Side::Sell => ("SELL", theme.sell),
        };

        let highlight = blink_on && idx == 0;
        let highlight_bg = blend_color(theme.bg, side.1, 0.22);
        let line_style = if highlight {
            Style::default().bg(highlight_bg)
        } else {
            Style::default()
        };

        let line = Line::from(vec![
            Span::styled(
                format!("{:<8}", fmt_trade_time(&t.ts)),
                Style::default().fg(theme.muted),
            ),
            Span::raw(" "),
            Span::styled(format!("{:<4}", side.0), Style::default().fg(side.1)),
            Span::raw(" "),
            Span::styled(
                format!("{:>18}", fmt_price(t.price)),
                Style::default().fg(theme.fg).add_modifier(if highlight {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
            ),
            Span::raw(" "),
            Span::styled(
                format!("{:>16}", fmt_size(t.size)),
                Style::default().fg(theme.muted),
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
    let para = Paragraph::new(lines).style(Style::default().bg(theme.bg));
    frame.render_widget(para, list_area);
}

fn render_footer(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme, view: ViewMode) {
    let key_primary = Style::default()
        .fg(theme.bg)
        .bg(theme.accent)
        .add_modifier(Modifier::BOLD);
    let key_alt = Style::default()
        .fg(theme.bg)
        .bg(theme.accent2)
        .add_modifier(Modifier::BOLD);

    let toggle_label = match view {
        ViewMode::Main => "widgets",
        ViewMode::Widgets => "main",
    };

    let left = Line::from(vec![
        Span::styled(" q ", key_primary),
        Span::styled("quit  ", theme.footer),
        Span::styled(" j/k ", key_alt),
        Span::styled("move  ", theme.footer),
        Span::styled(" r ", key_primary),
        Span::styled("refresh  ", theme.footer),
        Span::styled(" t ", key_alt),
        Span::styled(toggle_label, theme.footer),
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

fn flash_on(when: Option<Instant>, window: Duration, period: Duration) -> bool {
    let Some(t) = when else {
        return false;
    };
    if t.elapsed() > window {
        return false;
    }
    let period_ms = period.as_millis().max(1);
    (t.elapsed().as_millis() / period_ms) % 2 == 0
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

fn best_bid_ask(state: &AppState) -> (Option<f64>, Option<f64>) {
    let bid = state.bids.first().map(|l| l.price);
    let ask = state.asks.first().map(|l| l.price);
    (bid, ask)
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

fn trade_prices(state: &AppState, max: usize) -> Vec<f64> {
    let mut prices: Vec<f64> = state
        .trades
        .iter()
        .rev()
        .take(max.max(1))
        .map(|t| t.price)
        .filter(|p| *p > 0.0)
        .collect();
    prices.reverse();
    prices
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

fn ema_series(prices: &[f64], period: usize) -> Vec<f64> {
    if prices.is_empty() {
        return Vec::new();
    }

    let period = period.max(1);
    let alpha = 2.0 / (period as f64 + 1.0);
    let mut out = Vec::with_capacity(prices.len());
    let mut ema = prices[0];
    out.push(ema);
    for &p in prices.iter().skip(1) {
        ema = alpha * p + (1.0 - alpha) * ema;
        out.push(ema);
    }
    out
}

fn trade_volatility_bps(prices: &[f64]) -> Option<f64> {
    if prices.len() < 2 {
        return None;
    }
    let mut returns = Vec::with_capacity(prices.len().saturating_sub(1));
    for i in 1..prices.len() {
        let prev = prices[i - 1];
        let curr = prices[i];
        if prev > 0.0 {
            returns.push((curr - prev) / prev);
        }
    }
    if returns.is_empty() {
        return None;
    }
    let mean = returns.iter().sum::<f64>() / returns.len() as f64;
    let var = returns
        .iter()
        .map(|r| {
            let d = r - mean;
            d * d
        })
        .sum::<f64>()
        / returns.len() as f64;
    Some(var.sqrt() * 10_000.0)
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

fn trades_in_last_secs(state: &AppState, secs: i64) -> Option<usize> {
    let now = Local::now();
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
        } else {
            break;
        }
    }
    if parsed == 0 { None } else { Some(count) }
}

fn sparkline_from_values(values: &[f64]) -> Vec<u64> {
    if values.is_empty() {
        return Vec::new();
    }
    let mut max_v: f64 = 0.0;
    for v in values {
        max_v = max_v.max(*v);
    }
    if max_v <= 0.0 {
        return vec![0; values.len()];
    }
    values
        .iter()
        .map(|v| ((v / max_v) * 100.0).round().clamp(0.0, 100.0) as u64)
        .collect()
}

fn sparkline_from_series(values: &[f64], floor: u64) -> Vec<u64> {
    if values.is_empty() {
        return Vec::new();
    }

    let mut min_v = f64::MAX;
    let mut max_v = f64::MIN;
    for v in values {
        min_v = min_v.min(*v);
        max_v = max_v.max(*v);
    }

    let range = (max_v - min_v).abs();
    let floor = floor.min(100);
    if range < f64::EPSILON {
        return vec![50; values.len()];
    }

    values
        .iter()
        .map(|v| {
            let scaled = (((v - min_v) / range) * 100.0).round().clamp(0.0, 100.0) as u64;
            scaled.max(floor)
        })
        .collect()
}

fn size_buckets(trades: &[Trade]) -> Option<[usize; 4]> {
    let mut sizes: Vec<f64> = trades.iter().map(|t| t.size).filter(|s| *s > 0.0).collect();
    if sizes.is_empty() {
        return None;
    }
    let mut sorted = sizes.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let len = sorted.len();
    let q1 = sorted[(len * 25) / 100];
    let q2 = sorted[(len * 50) / 100];
    let q3 = sorted[(len * 75) / 100];
    let mut buckets = [0usize; 4];
    for s in sizes.drain(..) {
        if s <= q1 {
            buckets[0] += 1;
        } else if s <= q2 {
            buckets[1] += 1;
        } else if s <= q3 {
            buckets[2] += 1;
        } else {
            buckets[3] += 1;
        }
    }
    Some(buckets)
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

fn fmt_num(x: f64) -> String {
    format!("{:.*}", NUM_DECIMALS, x / DISPLAY_SCALE)
}

fn fmt_num_signed(x: f64) -> String {
    format!("{:+.*}", NUM_DECIMALS, x / DISPLAY_SCALE)
}
