use std::{sync::mpsc, time::Duration};

use crate::{
    config::BASE_URL,
    models::{BookLevel, Market, Side, Trade},
};

#[derive(Debug)]
pub enum Command {
    LoadMarkets,
    LoadMarketData {
        market_id: String,
        depth_levels: usize,
        trade_count: usize,
        precision: u32,
    },
    LoadTicker {
        market_id: String,
    },
}

#[derive(Debug)]
pub enum AppMsg {
    MarketsLoaded(Vec<Market>),
    TickerLoaded {
        market_id: String,
        last: f64,
        change_24h: f64,
        quote_volume_24h: Option<f64>,
    },
    MarketDataLoaded {
        bids: Vec<BookLevel>,
        asks: Vec<BookLevel>,
        trades: Vec<Trade>,
    },
    Status(String),
    Error(String),
}

pub fn net_worker(cmd_rx: mpsc::Receiver<Command>, msg_tx: mpsc::Sender<AppMsg>) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();

    let Ok(rt) = rt else {
        let _ = msg_tx.send(AppMsg::Error("failed to build async runtime".into()));
        return;
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("o2term/0.1")
        .build();

    let Ok(client) = client else {
        let _ = msg_tx.send(AppMsg::Error("failed to build HTTP client".into()));
        return;
    };

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            Command::LoadMarkets => {
                let _ = msg_tx.send(AppMsg::Status("Loading markets…".into()));
                let result = rt.block_on(fetch_markets(&client));
                match result {
                    Ok(markets) => {
                        let _ = msg_tx.send(AppMsg::MarketsLoaded(markets));
                    }
                    Err(e) => {
                        let _ = msg_tx.send(AppMsg::Error(format!("markets: {e}")));
                    }
                }
            }
            Command::LoadMarketData {
                market_id,
                depth_levels,
                trade_count,
                precision,
            } => {
                let depth = rt.block_on(fetch_depth(&client, &market_id, depth_levels, precision));
                let trades = rt.block_on(fetch_trades(&client, &market_id, trade_count));

                match (depth, trades) {
                    (Ok((bids, asks)), Ok(trades)) => {
                        let _ = msg_tx.send(AppMsg::MarketDataLoaded { bids, asks, trades });
                    }
                    (d, t) => {
                        if let Err(e) = d {
                            let _ = msg_tx.send(AppMsg::Error(format!("depth: {e}")));
                        }
                        if let Err(e) = t {
                            let _ = msg_tx.send(AppMsg::Error(format!("trades: {e}")));
                        }
                    }
                }
            }
            Command::LoadTicker { market_id } => {
                let result = rt.block_on(fetch_ticker_fields(&client, &market_id));
                match result {
                    Ok((last, chg, quote_volume_24h)) => {
                        let _ = msg_tx.send(AppMsg::TickerLoaded {
                            market_id,
                            last,
                            change_24h: chg,
                            quote_volume_24h,
                        });
                    }
                    Err(e) => {
                        let _ = msg_tx.send(AppMsg::Error(format!("ticker: {e}")));
                    }
                }
            }
        }
    }
}

async fn fetch_markets(client: &reqwest::Client) -> std::result::Result<Vec<Market>, String> {
    let url = format!("{BASE_URL}/v1/markets");
    let v: serde_json::Value = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let arr = find_array(&v).ok_or("could not find markets array in response")?;

    let mut out = Vec::new();
    for obj in arr {
        let id = get_str(obj, &["market_id", "id", "marketId"]).unwrap_or_default();
        let mut symbol = get_str(obj, &["symbol", "name", "market"]).unwrap_or_default();
        if symbol.is_empty() || symbol == id {
            if let (Some(base), Some(quote)) = (
                get_nested_str(obj, "base", &["symbol", "asset", "ticker"]),
                get_nested_str(obj, "quote", &["symbol", "asset", "ticker"]),
            ) {
                symbol = format!("{base}-{quote}");
            } else if let (Some(base), Some(quote)) = (
                get_str(obj, &["base_symbol", "base", "base_currency", "baseAsset"]),
                get_str(
                    obj,
                    &["quote_symbol", "quote", "quote_currency", "quoteAsset"],
                ),
            ) {
                symbol = format!("{base}-{quote}");
            }
        }
        if symbol.is_empty() {
            symbol = id.clone();
        }
        if id.is_empty() || symbol.is_empty() {
            continue;
        }
        let (last, chg, quote_volume_24h) = match fetch_ticker_fields(client, &id).await {
            Ok((last, chg, qv)) => (last, chg, qv),
            Err(_) => {
                let last = get_f64(obj, &["last", "last_price", "price"]).unwrap_or(0.0);
                let chg = get_f64(obj, &["change_24h", "price_change_24h", "changePercent24h"])
                    .unwrap_or(0.0);
                (last, chg, None)
            }
        };

        if last == 0.0 || chg == 0.0 {
            continue;
        }

        out.push(Market {
            id,
            symbol,
            last,
            change_24h: chg,
            quote_volume_24h,
        });
    }

    // sort by symbol for consistent UI
    out.sort_by(|a, b| a.symbol.cmp(&b.symbol));
    Ok(out)
}

async fn fetch_ticker_fields(
    client: &reqwest::Client,
    market_id: &str,
) -> std::result::Result<(f64, f64, Option<f64>), String> {
    let url = format!(
        "{BASE_URL}/v1/markets/ticker?market_id={}",
        urlencoding::encode(market_id)
    );
    let v: serde_json::Value = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let obj = if let Some(arr) = v.as_array() {
        arr.first().and_then(|x| x.as_object())
    } else {
        v.as_object()
    }
    .ok_or("ticker: missing object")?;

    let last = get_f64_obj(obj, &["last", "close", "price"]).unwrap_or(0.0);
    let percent =
        get_f64_obj(obj, &["percentage", "changePercent", "change_percent"]).unwrap_or(0.0);
    let change = percent * 100.0;
    let quote_vol = get_f64_obj(obj, &["quote_volume", "quoteVolume", "quote_vol"]);
    Ok((last, change, quote_vol))
}

async fn fetch_trades(
    client: &reqwest::Client,
    market_id: &str,
    count: usize,
) -> std::result::Result<Vec<Trade>, String> {
    let mut market_ids = vec![market_id.to_string()];
    if let Some(stripped) = market_id.strip_prefix("0x") {
        market_ids.push(stripped.to_string());
    }

    let param_keys = ["market_id", "market", "marketId"];
    let mut last_err = None;

    for mid in market_ids {
        for key in param_keys {
            let url = format!(
                "{BASE_URL}/v1/trades?{key}={}&count={}&direction=desc",
                urlencoding::encode(&mid),
                count
            );

            match fetch_trades_once(client, &url).await {
                Ok(trades) => return Ok(trades),
                Err(e) => {
                    let retryable = e.starts_with("http 400");
                    last_err = Some(e.clone());
                    if !retryable {
                        return Err(e);
                    }
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| "trades: no valid request".into()))
}

async fn fetch_trades_once(
    client: &reqwest::Client,
    url: &str,
) -> std::result::Result<Vec<Trade>, String> {
    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        let snippet = body.trim().chars().take(160).collect::<String>();
        return Err(format!("http {status}: {snippet}"));
    }
    if body.trim().is_empty() {
        return Ok(Vec::new());
    }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;

    let arr = v
        .get("trades")
        .and_then(|x| x.as_array())
        .or_else(|| find_array(&v))
        .ok_or("could not find trades array in response")?;
    let mut out = Vec::new();

    for obj in arr {
        let price = get_f64(obj, &["price", "p"]).unwrap_or(0.0);
        let size = get_f64(obj, &["size", "amount", "qty", "q", "quantity"]).unwrap_or(0.0);

        let side = match get_str(obj, &["side", "taker_side", "direction"]).as_deref() {
            Some(s) if s.eq_ignore_ascii_case("buy") => Side::Buy,
            Some(s) if s.eq_ignore_ascii_case("sell") => Side::Sell,
            _ => {
                // fallback: maybe boolean like is_buy
                if get_bool(obj, &["is_buy", "isBuy"]).unwrap_or(false) {
                    Side::Buy
                } else {
                    Side::Sell
                }
            }
        };

        let ts = get_str(obj, &["ts", "time", "timestamp"]).unwrap_or_else(|| "-".into());
        out.push(Trade {
            ts,
            side,
            price,
            size,
        });
    }

    Ok(out)
}

async fn fetch_depth(
    client: &reqwest::Client,
    market_id: &str,
    levels: usize,
    precision: u32,
) -> std::result::Result<(Vec<BookLevel>, Vec<BookLevel>), String> {
    let url = format!(
        "{BASE_URL}/v1/depth?market_id={}&count={}&precision={}",
        urlencoding::encode(market_id),
        levels,
        precision
    );

    let v: serde_json::Value = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    // try common keys + o2.app shape: { orders: { buys: [], sells: [] } }
    let bids_v = v
        .get("bids")
        .or_else(|| v.get("data").and_then(|d| d.get("bids")))
        .or_else(|| v.get("orders").and_then(|o| o.get("buys")));
    let asks_v = v
        .get("asks")
        .or_else(|| v.get("data").and_then(|d| d.get("asks")))
        .or_else(|| v.get("orders").and_then(|o| o.get("sells")));

    let bids = parse_levels(bids_v).unwrap_or_default();
    let asks = parse_levels(asks_v).unwrap_or_default();

    Ok((bids, asks))
}

fn parse_levels(v: Option<&serde_json::Value>) -> Option<Vec<BookLevel>> {
    let arr = v?.as_array()?;
    let mut out = Vec::new();
    for item in arr {
        if let Some(obj) = item.as_object() {
            let price = get_f64_obj(obj, &["price", "p"]).unwrap_or(0.0);
            let size = get_f64_obj(obj, &["size", "s", "amount", "q", "quantity"]).unwrap_or(0.0);
            out.push(BookLevel { price, size });
        } else if let Some(a) = item.as_array() {
            // sometimes depth is [[price, size], ...]
            let price = a.get(0).and_then(|x| x.as_f64()).unwrap_or(0.0);
            let size = a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0);
            out.push(BookLevel { price, size });
        }
    }
    Some(out)
}

fn find_array(v: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    if let Some(a) = v.as_array() {
        return Some(a);
    }
    for key in ["data", "markets", "result", "items"] {
        if let Some(a) = v.get(key).and_then(|x| x.as_array()) {
            return Some(a);
        }
    }
    // nested common shapes: { data: { markets: [...] } }
    if let Some(a) = v
        .get("data")
        .and_then(|d| d.get("markets"))
        .and_then(|x| x.as_array())
    {
        return Some(a);
    }
    None
}

fn get_str(v: &serde_json::Value, keys: &[&str]) -> Option<String> {
    let obj = v.as_object()?;
    for k in keys {
        if let Some(val) = obj.get(*k) {
            if let Some(s) = val.as_str() {
                return Some(s.to_string());
            }
            if let Some(n) = val.as_i64() {
                return Some(n.to_string());
            }
            if let Some(n) = val.as_u64() {
                return Some(n.to_string());
            }
        }
    }
    None
}

fn get_nested_str(v: &serde_json::Value, outer: &str, keys: &[&str]) -> Option<String> {
    let nested = v.get(outer)?;
    get_str(nested, keys)
}

fn get_f64(v: &serde_json::Value, keys: &[&str]) -> Option<f64> {
    let obj = v.as_object()?;
    get_f64_obj(obj, keys)
}

fn get_f64_obj(obj: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(val) = obj.get(*k) {
            if let Some(f) = val.as_f64() {
                return Some(f);
            }
            if let Some(s) = val.as_str() {
                if let Ok(f) = s.parse::<f64>() {
                    return Some(f);
                }
            }
            if let Some(i) = val.as_i64() {
                return Some(i as f64);
            }
        }
    }
    None
}

fn get_bool(v: &serde_json::Value, keys: &[&str]) -> Option<bool> {
    let obj = v.as_object()?;
    for k in keys {
        if let Some(val) = obj.get(*k) {
            if let Some(b) = val.as_bool() {
                return Some(b);
            }
            if let Some(s) = val.as_str() {
                if s.eq_ignore_ascii_case("true") {
                    return Some(true);
                }
                if s.eq_ignore_ascii_case("false") {
                    return Some(false);
                }
            }
        }
    }
    None
}

// tiny dependency for URL encoding; keep it inline for simplicity
mod urlencoding {
    pub fn encode(s: &str) -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{:02X}", b),
            })
            .collect()
    }
}
