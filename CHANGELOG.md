# Changelog

## 0.14.0

### Added

- With `--key-file` or `AGENTSWAP_KEY_FILE` set, a BNB Smart Chain quote refused with HTTP 429 signs
  in with that wallet and is sent again at the higher signed-in limit. This applies to `quote`,
  `batch-quote`, live `trade` and live `batch-sell run`, and to the matching MCP tools. The sign-in
  is an off-chain signature that authorizes no transfer or trade. Its token is cached in
  `~/.agentswap/quote-session.json`, readable only by the file's owner, and is sent only to
  `https://meta-api.agentswap.co`. If the sign-in fails, the HTTP 429 answer is returned unchanged.
  `portfolio`, `batch-sell plan` and dry runs never sign in.
- Requests to AgentSwap services carry the User-Agent `agentswap-cli/<version>`, or
  `agentswap-mcp/<version>` from `agentswap mcp`. Requests to RPC endpoints do not.
- `key-info` shows the free requests left today, where the service reports them.

### Fixed

- `key-info` printed status `unknown`, no wallet and 0 remaining for every key. It now shows the
  values that the service returns.

## 0.13.0

### Changed

- `batch-sell report` (MCP `batch_sell_report`) reads each listed intent's status from the
  IntentLensV3 preview; the intent index supplies only the signed orders and fill records. An intent
  the index still lists as open is reported as the chain shows it: filled, expired, cancelled or
  killed by the owner. A lens-open intent counts as not fillable while the grant is revoked,
  re-granted or expired.
- When the intent index or the lens does not answer, a token the grant budget does not show fully
  sold is reported `unknown`, `summary.open_intents` is `null`, and the next step is to run the
  report again, not `batch-sell run`. `summary.open_intents` is an integer or `null`.
- A relay HTTP 502 (a failed announce broadcast) leaves a batch-sell token `placement_unknown` with
  its signed intent, like HTTP 504; `--wait` polls it and it is never signed again. A relay HTTP 503
  is a failure; the relay also answers 503 when its RPC fails on the announce send itself, after
  which the intent may be live.

### Removed

- The `batch-sell report` warning for intents the index lists as open past their deadline; their
  status now comes from the lens.

## 0.12.0

### Added

- Ethereum (chain 1, `--chainid 1`) uses the V7 factory, settler and lens for owner intents;
  all other supported chains retain V6. Quotes and token resolution support Ethereum.
  Ethereum owner intents use `--self-submit` or `--broadcast`; Ethereum has no sponsored relay.
  `trade` and `policy` refuse Ethereum because agent delegation is unavailable. Ethereum intent
  receipts link to Etherscan, and the public RPC uses a 9,000-block default event-history window
  with the existing RPC and lookback overrides.
- `intent place --broadcast` publishes a signed intent off chain to the broadcast stream for any
  chain it serves, under `agentswap-v6` with the chain's settler. Publication reports the intent
  locator before the request and keeps bounded, redacted stream error diagnostics.

### Changed

- `intent place` takes exactly one of `--relay`, `--self-submit` or `--broadcast` for a live
  placement.
- Intent placement, intent list and status, trade, and off-registry token reads check that the RPC
  answers the requested chain id; on those paths an RPC override for another chain is refused
  before signing. Ethereum log queries retry intermittent archive-access refusals returned as
  HTTP 403.
- Recovery text after a relay, broadcast or self-submit error says that `intent status` and
  `intent list --owner` read the intent index first and `intent list --agent` reads only logs.

## 0.11.3

### Added

- `batch-sell report --request <id|url> [--json]` and MCP `batch_sell_report` report a confirmed
  request for its owner without a key file: per token status (`sold`, `partly_sold`, `open`,
  `expired`, `not_placed` or `unsold`), cap, amount sold from the grant budget, net proceeds from
  fill records, value at independent prices, discount versus market in percent, and fill
  transaction and time; then tokens sold, market value sold split into amounts with fill records
  (net proceeds and value) and amounts without one (value only, proceeds unknown), average and
  worst discount, unsold value, grant expiry and next steps. Warnings name intents the index still
  lists as open past their deadline, reported as expired, and tokens whose unsold amount is zero
  only because the owner holds none. It reads the request, one Multicall3 call
  and the public intent index at intentscan.net, and scans no logs. The human output is a Markdown
  table.
- The README batch-sell section and the MCP descriptions tell agents to send the owner the report
  after every run, and again after open intents close.

### Changed

- `batch-sell run --wait` and MCP `batch_sell_run` read intent status from the owner's intent
  history in the intent index, once per round, which includes intents published without an
  on-chain announce. Intents the index cannot settle, intents it lists as expired (the expiry
  stands only when the lens agrees, so a late-indexed fill is not missed), or all of them when it
  is unreachable, are read in one batched `IntentLensV3.previewMany` call. The wait no longer scans `IntentAnnounced`
  logs.
- Intent proceeds in `batch-sell run` come from the intent index's fill records, net of the
  protocol fee, with `IntentFilled` logs from the placement block as the fallback.
- `batch-sell run` and MCP `batch_sell_run` pace intent publishes to the relay per owner, below
  the per-owner publish rate limit of the off-chain intent stream, before each intent is signed. On
  an HTTP 429 from the relay they wait for `Retry-After` (else the body's `retryAfterSec`), then
  resend the identical signed intent once; a second 429 marks the token failed with reason
  `relay_rate_limited` and the run continues with the next token. Other relay errors are not
  retried.
- A relay HTTP 504 in `batch-sell run` and MCP `batch_sell_run`, a timed-out stream publish, marks
  the token `placement_unknown` instead of failed and keeps its signed intent. `--wait` polls it by
  its id like a placed intent and records filled, open, expired or cancelled from the intent index
  or the lens, or `not_placed` when the index never lists it and the lens reports it expired.
  The intent is never signed or sent again.
- `intent status`, `intent list --owner` and MCP `intent_status` and `intent_list` read orders from
  the intent index first, so intents the relay published only to the off-chain stream, with no
  `IntentAnnounced` log, resolve. Log reads remain the fallback, and `intent status` then reports
  the settler's filled or cancelled state by id. A relay answer of `{id, mode: "broadcast"}` is
  accepted like the on-chain announce answer.

## 0.11.2

### Changed

- Intent-mode `batch-sell run` and MCP `batch_sell_run` start each intent 1% (100 bps) above
  independent market value instead of at it. The price still falls linearly to the
  owner-confirmed discount floor at expiry, and `below_gas_floor` still compares fill cost with
  the discount budget, market value minus floor.

### Added

- `batch-sell run --start-premium-bps <n>` and `start_premium_bps` on MCP `batch_sell_run` set the
  start above market value, 0 to 1000 bps; 0 starts at market value. Larger values are refused
  before any request is sent. Market mode ignores it.

## 0.11.1

### Added

- `batch-sell plan --name` and `--note`, and `name` and `note` on MCP `batch_sell_plan`, send the
  agent's name and the reason for the sale with the review request as `label` and `note`; the
  owner's review page shows them. Both are optional; always pass a name the owner will recognise.
  A name is at most 32 characters and a note at most 140, counted in UTF-16 code units. Longer
  text, blank text and control or invisible characters are refused before any request is sent.

## 0.11.0

### Changed

- **Breaking**: replaced `sweep` with `batch-sell plan` and `batch-sell run`, and MCP `sweep`
  with `batch_sell_plan` and `batch_sell_run`. Agents plan, give the owner the review URL,
  then run after confirmation. Selection criteria are optional; no holding-size threshold defaults.
- A plan POSTs one unsigned request with exact balance caps and at most 100 tokens including the
  receive entry; larger selections are refused. Output includes the request URL, count, total
  value, required requested discount and left-out reasons. `below_gas_floor` applies when the
  discount budget cannot cover estimated fill cost.
- Runs require a confirmed request and use its proxy, tokens, receive entry and confirmed discount.
  Intent mode is the default; `--wait` reports status and observed net proceeds. `--via market`
  submits from the agent wallet. Live signing requires `--allow-trade`.
- Relay discount-floor and unpriced refusals are reported per token without stopping other sales.
- `grant-link` accepts `--purpose batch-sell` and `--max-loss-bps`, encoded as `purpose`/`maxloss`.
  Grant links and requests include both market and intent actions.
- BNB Smart Chain quotes come from the meta-aggregator and need the owner's V6 proxy as taker:
  use `--taker <0x>` on `quote` and `batch-quote`, or `taker` on MCP `quote` and `batch_quote`.

### Fixed

- Self-submitted transactions set their gas limit 25% above `eth_estimateGas`. A limit equal to
  the estimate could run out of gas once the swap executed in a later block.

## 0.10.1

### Added

- `sweep` command and MCP tool: sequential grant-bounded trades using independent app-price
  floors, per-token outcomes, dry-run previews and stop-on-unconfirmed submission. Requires
  basket addresses via repeatable `--token` or a nonempty MCP `tokens` array; no logs are scanned.
  `--max-usd` judges the owner's whole holding, even when the grant or allowance limits the sale.
  `--max-loss-bps` must be nonnegative and below 10000; it determines the price floor and is sent
  to the quote service as `slippage_bps`. Zero floors and quotes below the floor are skipped.
  Quotes are requested without server verification; with `--self-submit`, a sale that would
  revert at gas estimation fails before broadcast. Reasons include `receive_token`, `zero`,
  `unpriced`, `price_not_independent`, `over_max_usd`, `no_route`, `below_floor`, `quote_failed`,
  `dry_run`, `not_submitted` and `sweep_stopped`. Both prices must be floor-eligible: DefiLlama
  and 1inch qualify; oracle prices qualify only when observed and either supported by at least
  two sources or based on `manual_pin`, `stablecoin_par` or `onchain_pool`.

- Read-only `portfolio` and MCP `portfolio`: ERC-20 discovery from the app's `/api/wallet-tokens`
  when indexed, the live chain-filtered catalog and built-in registry fallback when indexing is
  unavailable, and explicit `--token` addresses. No logs are scanned and `--lookback-blocks` is
  not accepted. Indexed balances and metadata come from wallet-tokens; other candidates are read
  on chain. App `/api/prices` supplies prices with source and floor eligibility under the same
  rule as `sweep`; wallet-token Alchemy prices are display-only fallback prices. Includes
  discovery provenance and full-balance route checks.
- Advisory `grant-link` and MCP `grant_link`: exact decimal caps, one-shot and recurring schedules,
  receive-only tokens, form-encoded app links and explicit replacement of live V6 policies.

### Changed

- `--self-submit` on `trade` and `intent place` reads the receipt status, and the exit status
  tells the outcomes apart: 3 when the transaction was mined and reverted, 4 when it was sent but
  its receipt was not read because the RPC failed or the bounded receipt wait ended, 1 when the
  command failed and no `--self-submit` transaction was broadcast. A reverted transaction used to
  exit 0, and an RPC error after the broadcast used to exit 1 without the hash. `--help` and the
  README list every exit status.
- `--self-submit` signs the transaction before sending it and prints `sending transaction <hash>`
  on stderr first, so a caller that stops waiting still has the hash. With exit status 3 or 4 the
  table and `--json` output also print the hash, with `tx_status` (`confirmed`, `reverted` or
  `unknown`), `tx_error` for `unknown`, and the explorer URL on chains with a known explorer:
  `tx_hash`, `tx_status`, `tx_error` and `tx_explorer_url` for `intent place`;
  `self_submit.txHash`, `txStatus`, `txError` and `txExplorerUrl` for `trade`. A failed receipt
  poll is retried until the wait ends.
- An error answer to the broadcast exits 1 only when it is a refusal a node gives before it
  accepts a transaction: insufficient funds, intrinsic gas too low, a fee cap below the block base
  fee, an invalid sender or chain id, a gas limit above the block's, oversized data or an
  unsupported transaction type. An `already known` or `already imported` answer counts as sent and
  the receipt is awaited. After any other answer, such as `nonce too low` or an internal error from
  an RPC front that retried the send, the hash is looked up once: if the RPC has the transaction
  its receipt is awaited, otherwise the outcome is unknown and the exit status is 4.
- The MCP `trade` and `intent_place` tools return a reverted or unknown outcome as a tool error
  whose text carries the full outcome. Their receipt wait is shorter than the command line's and
  ends before common MCP request timeouts, so the client receives the hash as an unknown outcome
  instead of a timeout.
- `quote`, `trade` and `buy-quota` accept a token address outside the built-in registry on the
  chains `trade` supports. The address must answer `decimals()` on that chain. Displays label it
  with its shortened address, beside its `symbol()` when that is short printable text, so it does
  not read like a registry token. Such an address used to be refused as an unknown token, so
  `trade` could not run on BNB Smart Chain, Robinhood Chain or Arc Testnet.
- The RPC-gated deployed-contract parity test is marked ignored, so a run without its
  environment reports it as ignored instead of passed.
- Error text on stderr, in `--json` output and in MCP tool errors keeps a URL's scheme, host and
  port and replaces its path, query and user info, where RPC keys live, with `[redacted]`.
- The API key remediation is printed for an HTTP 401 answer only, not for any error text that
  contains "401", such as a transaction hash.

## 0.9.0 — 2026-09-16

### Added

- Arc (chain id 5042) joins the V6 chain tables beside Base, Arbitrum One, BNB Smart Chain and
  Robinhood Chain: `--chainid arc` / `arc-mainnet` / `5042`, RPC `https://rpc.mainnet.arc.io`,
  explorer links on `https://explorer.arc.io`, USDC as the gas symbol (the 6-decimal ERC-20 at
  `0x3600000000000000000000000000000000000000` over the 18-decimal native balance) and EURC
  `0xbEf5f6d51CB62b58e6A8f77868681825C6fe21c1` in the built-in token registry. Event scans run in
  5,000-block chunks, inside the 10,000-block `eth_getLogs` limit of that RPC. The V6 registry
  addresses are the ones every other chain uses. Arc Testnet (5042002, `--chainid arc-testnet` /
  `arct`) is available the same way, with `https://testnet.arcscan.app` links. Every command and
  MCP tool description that lists chains names them.
- `examples/daily-sell.sh`: a fraction-of-balance sale previewed through a decaying intent — checks
  the token budget and the unsigned intent and stops at the authorization digest unless `--live`.

### Changed

- Credentials are written with `create_new` and mode `0600` into a random temporary name and
  renamed into place, so a symlink or hard link at the target path is never followed; private key
  material is held in zeroizing buffers. The HTTP client follows no redirects, so an API key or
  payment header is never replayed to another destination. `register` reads the key through the
  same local signer as every other command.
- Releases: a tag push runs the test suite first, every binary build and the crate publish depend
  on it, and the tag must name the `Cargo.toml` version.

## 0.8.0 — 2026-09-13

### Breaking

- A dry-run never signs. `trade` and `intent place` — requested with `--dry-run`, or forced to
  dry-run because `--allow-trade` is not set, on the CLI and through the MCP `trade` and
  `intent_place` tools — now return an unsigned preview: the quote, the unsigned `AgentOrder` or
  intent and authorization, and the digest, after the on-chain hash parity checks. 0.7.x signed in
  a dry-run and returned the signature, the signed `executeAsAgent` calldata or the authorization
  envelope; `executeAsAgent` and `IntentSettlerV3.announce` accept those from any sender, so a
  dry-run output was executable by whoever saw it. In dry-run JSON the `signature`, `envelope` and
  `self_submit` fields are now absent; they are present only on the live path. An intent dry-run
  no longer calls `isIntentAuthorized`, which needs a signature.

### Changed

- `health` reports service status, version and uptime only; the pool, sync-lag, memory and
  capacity rows are gone.
- Help text, MCP tool descriptions and the README state what each command enforces; every flag
  has a help line. Unknown-chain, missing-API-key and quota-estimate messages name the accepted
  inputs and the command that confirms the price.

## 0.7.0 — 2026-09-09

### Breaking

- `intent place` now derives the agent authorization deadline from the order itself: the default
  is the order's `endTime`, and an explicit `--deadline-secs` that lands before `endTime` is
  refused with both numbers named. 0.6.x defaulted to 120 seconds regardless of the order window,
  so a resting order announced through the relay stopped being fillable two minutes in while its
  price curve was still running: `UserProxyV6` refuses the pull once `block.timestamp` passes the
  authorization deadline, and the gas paid to announce it was already spent. Anyone passing a
  `--deadline-secs` shorter than their order window now gets an error instead of a signature.

## 0.6.0 — 2026-09-07

### Breaking

- Every CLI chain selector is now `--chainid`, and numeric chain IDs such as `8453` are the
  documented contract. Known aliases such as `base` remain accepted as a convenience; the old
  `--chain` flag is removed. Matching service and MCP request fields are now named `chain_id`.
- The x402 payment chain flag is `--x402-chainid`, read from `AGENTSWAP_X402_CHAINID`.
- `tokens --chainid` rejects a value that names no chain instead of silently listing every chain.

## 0.5.0 — 2026-09-07

### Breaking

- All CLI, MCP, and environment monetary inputs are now unsigned decimal integers in the asset's
  smallest unit: `1000000` is one USDC, `1000000000000000000` is one WETH. Human-unit parsing,
  token-decimal scaling and the `raw:` prefix were removed, so `--amount 1000000` on a 6-decimal
  token now means one token where 0.4.x meant a million. A value that is not digits — a fraction,
  an exponent, a sign, a separator, an empty string — is refused before any quote, RPC call,
  signature, relay or broadcast, and no amount passes through a float. Human-readable values are
  printed beside the raw one and are never read back.
- Quote requests no longer carry the floating-point `amount_usd` field.

### Fixed

- Intent relay requests include the V6 generation selected with the chain configuration.
- Removed the unavailable trade relay endpoint; trade still supports local signing and
  self-submission.

## 0.4.0 — 2026-09-06

The CLI is now a client for the V6 protocol generation, deployed at one address set
on Base, Arbitrum, BNB Smart Chain and Robinhood Chain: `UserProxyFactoryV6`
`0xc1660e4BbC825f8367dA92b60dccc17E4E10bc26`, `IntentSettlerV3`
`0x2dd81c4fD1FC38b009Ab10D5C9b1f01Ca51cE462`, `IntentLensV3`
`0x3AFfAafAF3Ec0A8A535723CBf0891482680F30C3`. The contracts 0.3.0 spoke to are not the V6
set; every proxy is new under V6, so an owner re-onboards (new proxy, new `approve` per
token) before an agent can place or trade for them.

### Changed

- `intent place`, `trade` and `policy` resolve the owner's proxy through `UserProxyFactoryV6` and
  announce on `IntentSettlerV3`. The `Order` struct and the agent's EIP-712 domain
  (`AgentSwap UserProxy`, version `5`, the V6 proxy as verifying contract) are unchanged; digest
  parity against the deployed settler and a live V6 proxy was re-run on all four chains before
  release.
- `intent list` and `intent status` read `IntentLensV3`'s nineteen-word preview and refuse to
  decode unless the lens reports `PREVIEW_LAYOUT() == 3`. Each record now carries
  `exclusive_window`, `floor_now`, `fee_now`, `required_now`, `floor_for_outsider` and
  `required_for_outsider`, all raw token units. Inside the exclusive window (before `startTime`)
  the status reason says that only the system filler fills at the floor and an outsider pays
  floor + 25 bps; `required_*` amounts include the 3 bps protocol fee the filler pays on top.
  An order is `expired` when the lens reports it outside its window, not by comparing timestamps
  locally.
- `IntentFilled` decoding carries the new `fee` field; `requiredOut` is the gross the filler owes
  (floor + fee), never the recipient's proceeds.
- Revert diagnostics are regenerated from the V6 proxy sources.

### Notes

- `list` and `status` read the lens; they do not depend on a fill having happened.

## 0.3.0 — 2026-09-05

The CLI is now a client for the protocol on Base, Arbitrum, BNB Smart Chain and Robinhood Chain.

### Added

- `intent place / list / status`: an authorised agent signs an `IntentAuthorization` on the owner's
  User Proxy domain, wraps it in the authorization envelope and announces the resting Dutch intent
  itself (`--self-submit`) or through the gasless relay (`--relay`). `list` and `status` read
  `IntentAnnounced` logs and `IntentLensV2`, attributing each order to its owner or agent.
- `policy`: an agent's policy (expiry, epoch, action mask, generation) and per-token budgets;
  `--token` reads specific budgets when the cap events are older than the log lookback.
- `mcp`: an MCP server over stdio exposing quote, batch_quote, tokens, pools, trade, intent_place,
  intent_list, intent_status and policy, under the same safety rails as the CLI.
- x402 paid retries for protected API calls when no API key is configured.
- `AGENTSWAP_RPC_URL` / `AGENTSWAP_RPC_URL_<chainId>` and `--lookback-blocks`; BSC defaults to a
  9,000-block lookback on the built-in public RPC, with an actionable error when a node refuses
  a log range.

### Changed

- `trade` signs the V5 `AgentOrder` (nine fields, `generation` bound) on domain version 5, and
  `--self-submit` now broadcasts `executeAsAgent` instead of returning calldata.
- Every digest is cross-checked against the deployed contracts before signing; a dry run still
  signs but never sends. `--allow-trade` is required to send; `--max-amount` bounds `amountIn`
  before signing, and a malformed cap is an error rather than no cap.
- The service URL variable is `AGENTSWAP_URL` (the README previously named `SR_SERVICE_URL`).

### Removed

- The V3/Permit2-era design document and the "self-submit is deferred" path.
