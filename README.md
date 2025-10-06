## Polygon Arbitrage Opportunity Detector Bot
## Overview

The Polygon Arbitrage Bot is a Rust-based application that detects potential arbitrage opportunities between token pairs (e.g., WETH/USDC) across two decentralized exchanges (DEXs) on the Polygon network.

-> Arbitrage is the practice of buying a token at a lower price on one exchange and selling it at a higher price on another, earning profit after fees and gas costs.

**This bot:**
-> Fetches real-time prices from two DEXs.

-> Calculates simulated profit for a fixed trade size.

-> Logs profitable opportunities to SQLite.

-> Periodically polls the blockchain for updated prices.

## Features

1. Multi-DEX Price Fetching: Uses ethers-rs to connect to Polygon RPC and fetch pair reserves.

2. Arbitrage Detection: Compares DEX prices and identifies opportunities above a configurable profit threshold.

3. Simulated Profit Calculation: Computes estimated profit in USDC, accounting for a simulated gas cost.

4. Persistent Logging: Stores detected opportunities in an SQLite database.

## Configurable: All key parameters (RPC URL, pair addresses, token addresses, trade size, minimum profit) are configurable via .env.

## Technology Stack

-> Blockchain: Polygon Network

-> DEX Interaction: Uniswap V2 / QuickSwap pairs (standard ABIs)

-> Tokens: WETH, USDC (configurable for other tokens)

-> Programming Language: Rust

-> Database: SQLite

## Dependencies:

-> ethers for blockchain interaction

-> sqlx for SQLite

-> tokio for async runtime

-> dotenv for configuration

-> tracing for logging

## Setup Instructions
1. Clone the Repository
git clone 
cd polygon-arb-bot

2. Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

3. Create .env Configuration
Create a .env file in the project root and paste the below details:
RPC_URL=https://polygon-bor.publicnode.com

DEX1_PAIR=0x853Ee4b2A13f8a742d64C8F088bE7bA2131f670d
DEX2_PAIR=0x34965ba0ac2451A34a0471F04CCa3F990b8dea27

TOKEN_WETH=0x7ceB23fD6bC0adD59E62ac25578270cFf1b9f619
TOKEN_USDC=0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174

TRADE_SIZE_USDC=1000
MIN_PROFIT_USDC=0.1
POLL_INTERVAL_SECS=15
SIMULATED_GAS_USDC=2.5

SQLITE_DB_PATH=....../polygon-arb-bot/arb_opportunities.db

Make sure to use actual DEX pair contract addresses for DEX1 and DEX2.

4. Build and Run
cargo run

** The bot will start polling prices and detecting arbitrage opportunities.**

## Database

-> The bot stores detected arbitrage opportunities in an SQLite database specified in .env (SQLITE_DB_PATH).

## Table schema:
```sql

ColumnTypeDescription

id	INTEGER PRIMARY KEY AUTOINCREMENT	Unique ID
timestamp	TEXT	UTC timestamp of detection
dex_buy	TEXT	DEX contract where token is bought
dex_sell	TEXT	DEX contract where token is sold
price_buy	REAL	Price on buying DEX (USDC per WETH)
price_sell	REAL	Price on selling DEX (USDC per WETH)
profit_usdc	REAL	Simulated profit after gas cost

sqlite3 arb_opportunities.db
SELECT * FROM opportunities;
```
You can inspect the database using any SQLite client or CLI:

## Example Logs
-> INFO Starting Polygon Arbitrage Detector
-> INFO Connected to SQLite at C:/Users/WECOME/Downloads/polygon-arb-bot/arb_opportunities.db
-> INFO Polling prices at 2025-10-06 06:33:45 UTC
-> INFO Pair token0: 0x2791bca1f2de4661ed88a30c99a7a9449aa84174, token1: 0x7ceb23fd6bc0add59e62ac25578270cff1b9f619
-> INFO Reserves normalized: token0 = 1486365.194675, token1 = 326.138311
-> INFO Computed WETH/USDC price: 0.00021942
-> INFO Prices: DEX1 = 0.000219 WETH/USDC, DEX2 = 0.000220 WETH/USDC
-> INFO ARBITRAGE FOUND: Buy DEX1 -> Sell DEX2 | PROFIT = 0.12 USDC