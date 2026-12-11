-- Apple IAP order binding and transaction ledger. Existing orders remain readable.
ALTER TABLE subscription_orders ADD COLUMN IF NOT EXISTS app_account_token UUID;
CREATE UNIQUE INDEX IF NOT EXISTS uq_subscription_orders_app_account_token
  ON subscription_orders(app_account_token) WHERE app_account_token IS NOT NULL;

CREATE TABLE IF NOT EXISTS apple_subscription_owners (
  original_transaction_id TEXT PRIMARY KEY,
  user_id VARCHAR(64) NOT NULL,
  created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS apple_subscription_transactions (
  transaction_id TEXT PRIMARY KEY,
  original_transaction_id TEXT NOT NULL,
  order_id VARCHAR(64) NOT NULL REFERENCES subscription_orders(order_id),
  user_id VARCHAR(64) NOT NULL,
  product_id VARCHAR(64) NOT NULL,
  expires_at TIMESTAMP NOT NULL,
  revoked_at TIMESTAMP,
  signed_at TIMESTAMP NOT NULL,
  created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_apple_subscription_transactions_user
  ON apple_subscription_transactions(user_id, expires_at DESC);
CREATE INDEX IF NOT EXISTS idx_apple_subscription_transactions_original
  ON apple_subscription_transactions(original_transaction_id);
