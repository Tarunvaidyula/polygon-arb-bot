use std::env;
use std::sync::Arc;
use std::time::Duration;
use std::fs;
use std::path::Path;
use anyhow::Result;
use chrono::Utc;
use dotenv::dotenv;
use ethers_contract::abigen;
use ethers_core::types::Address;
use ethers_providers::{Http, Provider, Middleware};
use sqlx::SqlitePool;
use tokio::time::sleep;
use tracing::{info, warn};

abigen!(UniswapV2Pair, r#"[ 
    function getReserves() external view returns (uint112 reserve0, uint112 reserve1, uint32 blockTimestampLast)
    function token0() external view returns (address)
    function token1() external view returns (address)
]"#);

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .init();

    dotenv().ok();

    // Config
    let rpc_url = env::var("RPC_URL").unwrap_or_else(|_| "https://polygon-rpc.com".to_string());
    let dex1_pair = env::var("DEX1_PAIR").expect("DEX1_PAIR must be set in .env");
    let dex2_pair = env::var("DEX2_PAIR").expect("DEX2_PAIR must be set in .env");
    let token_weth = env::var("TOKEN_WETH").expect("TOKEN_WETH must be set");
    let token_usdc = env::var("TOKEN_USDC").expect("TOKEN_USDC must be set");
    let trade_size_usdc: f64 = env::var("TRADE_SIZE_USDC").unwrap_or_else(|_| "1000".to_string()).parse().unwrap_or(1000.0);
    let min_profit_usdc: f64 = env::var("MIN_PROFIT_USDC").unwrap_or_else(|_| "1.0".to_string()).parse().unwrap_or(1.0);
    let poll_interval_secs: u64 = env::var("POLL_INTERVAL_SECS").unwrap_or_else(|_| "15".to_string()).parse().unwrap_or(15);
    let simulated_gas_usdc: f64 = env::var("SIMULATED_GAS_USDC").unwrap_or_else(|_| "2.5".to_string()).parse().unwrap_or(2.5);

    info!("Starting Polygon Arbitrage Detector");
    info!("RPC: {}", rpc_url);

    let provider = Provider::<Http>::try_from(rpc_url.as_str())?.interval(Duration::from_millis(500u64));
    let client = Arc::new(provider);

    let dex1_addr: Address = dex1_pair.parse()?;
    let dex2_addr: Address = dex2_pair.parse()?;
    let pair1 = UniswapV2Pair::new(dex1_addr, client.clone());
    let pair2 = UniswapV2Pair::new(dex2_addr, client.clone());

    let db_path = env::var("SQLITE_DB_PATH")
        .unwrap_or_else(|_| "C:/Users/WECOME/Downloads/polygon-arb-bot/arb_opportunities.db".to_string());
    if let Some(parent) = Path::new(&db_path).parent() {
        fs::create_dir_all(parent)?;
    }
    let pool = SqlitePool::connect(&format!("sqlite://{}", db_path)).await?;
    info!("Connected to SQLite at {}", db_path);

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS opportunities (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp TEXT NOT NULL,
            dex_buy TEXT NOT NULL,
            dex_sell TEXT NOT NULL,
            price_buy REAL NOT NULL,
            price_sell REAL NOT NULL,
            profit_usdc REAL NOT NULL
        );
        "#
    )
    .execute(&pool)
    .await?;
    info!("Ensured opportunities table exists in database");

    loop {
        let now = Utc::now();
        info!("Polling prices at {}", now);

        let p1 = fetch_price(&pair1, &token_weth, &token_usdc).await;
        let p2 = fetch_price(&pair2, &token_weth, &token_usdc).await;

        match (p1, p2) {
            (Ok(price1), Ok(price2)) => {
                info!("Prices: DEX1 = {:.6} USDC/WETH, DEX2 = {:.6} USDC/WETH", price1, price2);

                if price1 <= 0.0 || price2 <= 0.0 {
                    warn!("Received non-positive price(s), skipping iteration");
                } else {
                    // Compute arbitrage profits
                    let weth_bought = trade_size_usdc / price1;
                    let usdc_received = weth_bought * price2;
                    let profit1 = usdc_received - trade_size_usdc - simulated_gas_usdc;

                    let weth_bought_2 = trade_size_usdc / price2;
                    let usdc_received_2 = weth_bought_2 * price1;
                    let profit2 = usdc_received_2 - trade_size_usdc - simulated_gas_usdc;

                    // Display and log profitable opportunities
                    if profit1 > min_profit_usdc {
                        info!("ARBITRAGE FOUND: Buy DEX1 -> Sell DEX2 | PROFIT = {:.6} USDC", profit1);
                        sqlx::query(
                            "INSERT INTO opportunities (timestamp, dex_buy, dex_sell, price_buy, price_sell, profit_usdc) VALUES (?, ?, ?, ?, ?, ?)"
                        )
                        .bind(now.to_rfc3339())
                        .bind(dex1_pair.clone())
                        .bind(dex2_pair.clone())
                        .bind(price1)
                        .bind(price2)
                        .bind(profit1)
                        .execute(&pool)
                        .await?;
                    }

                    if profit2 > min_profit_usdc {
                        info!("ARBITRAGE FOUND: Buy DEX2 -> Sell DEX1 | PROFIT = {:.6} USDC", profit2);
                        sqlx::query(
                            "INSERT INTO opportunities (timestamp, dex_buy, dex_sell, price_buy, price_sell, profit_usdc) VALUES (?, ?, ?, ?, ?, ?)"
                        )
                        .bind(now.to_rfc3339())
                        .bind(dex2_pair.clone())
                        .bind(dex1_pair.clone())
                        .bind(price2)
                        .bind(price1)
                        .bind(profit2)
                        .execute(&pool)
                        .await?;
                    }
                }
            }
            (Err(e1), Err(e2)) => warn!("Failed to fetch both prices: {:?} | {:?}", e1, e2),
            (Err(e), _) | (_, Err(e)) => warn!("Price fetch error: {:?}", e),
        }

        sleep(Duration::from_secs(poll_interval_secs)).await;
    }
}

async fn fetch_price(
    pair: &UniswapV2Pair<Provider<Http>>, 
    token_weth: &str, 
    token_usdc: &str
) -> Result<f64> {
    let code = pair.client().get_code(pair.address(), None).await?;
    if code.0.is_empty() {
        warn!("Contract code is empty, skipping this pair");
        return Ok(0.0);
    }

    // Fetch token addresses
    let t0: Address = pair.token_0().call().await?;
    let t1: Address = pair.token_1().call().await?;

    let weth_addr: Address = token_weth.parse()?;
    let usdc_addr: Address = token_usdc.parse()?;

    // Fetch reserves
    let (reserve0, reserve1, _ts) = pair.get_reserves().call().await?;
    
    // Normalize reserves to avoid massive decimals
    let decimals_t0 = 1e18; // assume WETH 18 decimals
    let decimals_t1 = 1e6;  // assume USDC 6 decimals

    let r0 = reserve0 as f64 / if t0 == weth_addr { decimals_t0 } else { decimals_t1 };
    let r1 = reserve1 as f64 / if t1 == weth_addr { decimals_t0 } else { decimals_t1 };

    info!("Reserves normalized: token0 = {:.6}, token1 = {:.6}", r0, r1);

    if r0 == 0.0 || r1 == 0.0 {
        warn!("Reserves are zero, skipping pair");
        return Ok(0.0);
    }

    // Compute price: USDC per WETH
    let price = if t0 == weth_addr && t1 == usdc_addr {
        r1 / r0
    } else if t1 == weth_addr && t0 == usdc_addr {
        r0 / r1
    } else {
        warn!("Pair does not contain both WETH and USDC — skipping this pair");
        0.0
    };

    info!("Computed WETH/USDC price: {:.8}", price);
    Ok(price)
}
