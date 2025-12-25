#[derive(Debug, Clone)]
pub struct Market {
    pub id: String,
    pub symbol: String,
    pub last: f64,
    pub change_24h: f64,
    pub quote_volume_24h: Option<f64>,
}

#[derive(Debug, Clone)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone)]
pub struct Trade {
    pub ts: String,
    pub side: Side,
    pub price: f64,
    pub size: f64,
}

#[derive(Debug, Clone)]
pub struct BookLevel {
    pub price: f64,
    pub size: f64,
}
