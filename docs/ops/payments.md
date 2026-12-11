# Payments operations

No payment provider, billing account, webhook, or customer balance exists. Staged HTTP requests could theoretically target a payment API, but Commuter provides no payment-specific rollback or exactly-once guarantee. Require downstream idempotency and independent financial reconciliation; never use Commuter as a ledger.
