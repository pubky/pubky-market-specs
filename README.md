# pubky-market-specs

Data formats for Pubky Market: shops, listings, drops, reviews, review responses, the private watchlist and order receipts, the purchase, order-receipt and drop-edition attestations, and the attestor records. One Rust crate validates, sanitizes, derives IDs and builds URIs; the same code compiles to WebAssembly for the npm package.

The normative description of every record is [SPEC.md](SPEC.md).

## Wire format

Shipping profiles, collections, and the optional `announcement`, `maxQuantityPerOrder`, `stockDisplay`, `shippingProfileId`, `shippingZones` and `shipsToCountries` members are additions with no counterpart in `pubky-app-specs`: records without them keep the bytes below, and readers that predate them ignore the additive members. Records keep the paths and JSON of the marketplace records in `pubky-app-specs` `0.6.2-marketplace.16` ([BitcoinErrorLog/pubky-app-specs](https://github.com/BitcoinErrorLog/pubky-app-specs), tag `v0.6.2-marketplace.16`, rev `5ef6e31e`). For records that carry none of those additions, both libraries accept or reject alike, except that this crate rejects a review whose `subjectPubky` is the same key as its record owner (`ownerPubky`) or as the owner of the path it is read from or built for, which `pubky-app-specs` accepts. For accepted input they write the same bytes, derive the same IDs and verify the same attestations. Only Rust and TypeScript names change, to the `PubkyMarket` form.

| Record | Path | Rust type | npm builder |
|---|---|---|---|
| Shop | `/pub/pubky.app/marketplace/v1/shop.json` | `PubkyMarketShop` | `buildShop` |
| Listing | `/pub/pubky.app/marketplace/v1/listings/{timestamp id}` | `PubkyMarketListing` | `buildListing` |
| Collection | `/pub/pubky.app/marketplace/v1/collections/{collection id}.json` | `PubkyMarketCollection` | `buildCollection` |
| Shipping profile | `/pub/pubky.app/marketplace/v1/shipping_profiles/{profile id}` | `PubkyMarketShippingProfile` | `buildShippingProfile` |
| Drop | `/pub/pubky.app/marketplace/v1/drops/{drop id}` | `PubkyMarketDrop` | `buildDrop` |
| Review | `/pub/pubky.app/marketplace/v1/reviews/{hash id}` | `PubkyMarketReview` | `buildReview` |
| Review response | `/pub/pubky.app/marketplace/v1/review_responses/{review id}` | `PubkyMarketReviewResponse` | `buildReviewResponse` |
| Attestor profile | `/pub/pubky.app/marketplace/v1/attestor/profile` | `PubkyMarketAttestorProfile` | `verifyAttestorProfile` |
| Attestor annotation | `/pub/pubky.app/marketplace/v1/attestor/annotations/{order ref}` | `PubkyMarketAttestorAnnotation` | `verifyAttestorAnnotation` |
| Watchlist (private) | `/priv/pubky.app/marketplace/v1/watchlist.json` | `PubkyMarketWatchlist` | `buildWatchlist` |
| Order receipt (private) | `/priv/pubky.app/marketplace/v1/receipts/{receipt id}` | `PubkyMarketOrderReceipt` | `buildOrderReceipt` |

The embedded attestations are `PubkyMarketPurchaseAttestation` (in a review's `eligibilityAttestation`), `PubkyMarketOrderReceiptAttestation` v1 and v2 (in a receipt's `receiptAttestation`) and `PubkyMarketDropEditionAttestation` (in a receipt's `editionAttestation`). The encrypted storage form of private records (`pubky-priv-aead/v1`, under `/priv/pubky.app/marketplace/v2/`) is specified in [SPEC.md](SPEC.md#encrypted-private-records-pubky-priv-aeadv1).

Social records (profiles, posts, tags, follows, files) belong to the social specs and are not in this crate. A tag on a listing or shop is a social record whose target is the listing or shop URI built here.

## Rust

```toml
[dependencies]
pubky-market-specs = { git = "https://github.com/pubky/pubky-market-specs" }
```

```rust
use pubky_market_specs::{shop_uri_builder, ParsedUri, PubkyMarketObject, Resource};

let uri = shop_uri_builder(owner.to_string());
assert_eq!(ParsedUri::try_from(uri.as_str())?.resource, Resource::Shop);

match PubkyMarketObject::from_uri(&uri, blob)? {
    PubkyMarketObject::Shop(shop) => println!("{}", shop.name),
    other => println!("{other:?}"),
}
```

`PubkyMarketObject::from_uri` parses, sanitizes and validates the public records an indexer reads, and verifies attestor records against the URI's owner. `ParsedUri` recognizes the public Market paths and returns `Resource::Unknown` for any other `pubky.app` path; the variant names and `Display` strings of `Resource` are those of `pubky-app-specs`. Private records are never indexed and have no `Resource`.

The `openapi` feature derives `utoipa::ToSchema` for the record types.

Version `0.3.0` adds:

- `pub source: Option<PubkyMarketShippingProfileSource>` on `PubkyMarketShippingProfile`, plus closed-world `PubkyMarketShippingRate::FlatFreeOver` and `PubkyMarketShippingRate::PerItemFreeOver` threshold rates, `quote_shipping_v2`, `quote_all_shipping_rates_v2`, and `bitcoin_rail_discount_minor` (`src/test_fixtures/shipping-quotes-v2.json`). Legacy `quote_shipping` / `quote_all_shipping_rates` fail closed (`SHIPPING_SUBTOTAL_REQUIRED`) on threshold rates, and `0.2.0` readers fail closed on the new `pricing` tags.
- `PubkyMarketCollection` (`/pub/pubky.app/marketplace/v1/collections/{id}.json`, `Resource::Collection`, `PubkyMarketObject::Collection`) with optional `slug`, `sortOrder`, and `rule` (`listing_ids` vs `tags`).
- `pub announcement: Option<PubkyMarketShopAnnouncement>` on `PubkyMarketShop`.
- `pub max_quantity_per_order: Option<i64>` and `pub stock_display: Option<PubkyMarketListingStockDisplay>` on `PubkyMarketListing`.

Because `PubkyMarketShippingProfile`, `PubkyMarketShop`, and `PubkyMarketListing` are exhaustive public structs, existing Rust struct literals must populate the new `Option` fields (`None`). JSON serialization and deserialization remain backward-compatible (`schemaVersion` stays `1`): `0.2.0` payloads omit the new fields and deserialize with `None`, and `None` values are omitted on serialization.

## npm

`cargo run --bin bundle_specs_npm` builds the package into `pkg/` (it needs `wasm-pack` and node); `npm pack` in `pkg/` produces the tarball to depend on.

```js
import { buildReview, buildMarketUri, verifyPurchaseAttestation } from "pubky-market-specs";

const { review, meta } = buildReview(ownerPubky, reviewJson);
// write JSON.stringify(review.toJson()) to meta.path on the owner's homeserver

const listingUri = buildMarketUri(sellerPubky, "listing", listingId);
const claims = verifyPurchaseAttestation(reviewJson);
```

Every `build*` function takes the owner's pubky and the record as a camelCase object, sanitizes and validates it, derives its ID where it has one, and returns `{ <record>, meta }` with `meta.id`, `meta.path` and `meta.url`. The record fields are `shop`, `listing`, `collection`, `drop`, `review`, `review_response`, `watchlist`, `order_receipt` and `shipping_profile`. `buildMarketUri(owner, kind, id?)` covers every kind in the table above (`shop`, `listing`, `collection`, `drop`, `review`, `review_response`, `watchlist`, `order_receipt`, `shipping_profile`, `attestor_profile`, `attestor_annotation`) and concatenates exactly as the per-kind builders of `pubky-app-specs` do: singletons ignore `id`, the other kinds require one, and neither the owner nor the id is validated. `parseMarketUri(uri)` returns `{ user_id, resource, resource_id }` as `parse_uri` does for Market records, and `unknown` for any other `pubky.app` path. The package also exports the shipping quote functions `quoteShipping`, `quoteAllShippingRates`, `quoteShippingV2`, `quoteAllShippingRatesV2`, `bitcoinRailDiscountMinor` and `legacyShippingOption` (see [SPEC.md](SPEC.md#pubkymarketshippingprofile)), `parsePurchaseAttestation`, `verifyPurchaseAttestation`, `itemCountKey`, `sellerRatingKey`, `priceDecade`, `priceWeight`, `parseOrderReceiptAttestation`, `verifyOrderReceiptAttestation`, `parseDropEditionAttestation`, `verifyDropEditionAttestation`, `verifyAttestorProfile` and `verifyAttestorAnnotation`.

## Names in pubky-app-specs

| pubky-app-specs `0.6.2-marketplace.16` | pubky-market-specs |
|---|---|
| `PubkyAppShop`, `PubkyAppListing`, `PubkyAppReviewResponse`, `PubkyAppWatchlist`, … | `PubkyMarketShop`, `PubkyMarketListing`, `PubkyMarketReviewResponse`, `PubkyMarketWatchlist`, … |
| `PubkyAppMarketplaceDrop`, `PubkyAppMarketplaceReview`, `PubkyAppMarketplaceOrderReceipt`, `PubkyAppMarketplaceLocation` | `PubkyMarketDrop`, `PubkyMarketReview`, `PubkyMarketOrderReceipt`, `PubkyMarketLocation` |
| `PubkyAppObject` (social and commerce) | `PubkyMarketObject` (commerce only) |
| `ParsedUri`, `Resource`, `PubkyId`, `*_uri_builder`, `traits::*`, constants | same names |
| `new PubkySpecsBuilder(owner).createShop(json)` and the other `create*` methods | `buildShop(owner, json)`, `buildListing`, `buildReview` (was `createMarketplaceReview`), `buildReviewResponse`, `buildWatchlist`, `buildOrderReceipt` (was `createMarketplaceOrderReceipt`), `buildDrop` (was `createMarketplaceDrop`) |
| result fields `marketplace_review`, `marketplace_drop` | `review`, `drop` |
| `listingUriBuilder(owner, id)` and the other per-kind JS URI builders | `buildMarketUri(owner, "listing", id)` |
| `parse_uri(uri)` | `parseMarketUri(uri)` (Market records only) |

## Parity with pubky-app-specs

[`parity/`](parity/) builds both libraries side by side and compares them on 18 seed records covering every kind, every structural mutation of every seed (other types, boundary numbers, edge-case strings, removed and unknown members), attestations re-signed after each claim or header mutation, attestor records re-signed after mutation, 28 forgeries (signatures with a flipped bit, signatures and attestor proofs by another key) that `pubky-app-specs` must reject and 6 re-signed controls it must accept, generated listing ids decoded against the clock, 1,582 URIs, 3,852 public keys, the price decade and weight tables, the constants and the paths. Any difference fails the check.

```sh
cd parity && cargo run --release -- check
```

It also writes [`test-vectors/market-records-v1.json`](test-vectors/market-records-v1.json): the seeds and a sample of the mutations with the exact outcome `pubky-app-specs` produced for each. `cargo test` replays the vectors against this crate alone, and the npm tests replay the seeds through the WebAssembly package. [`parity/js/parity.mjs`](parity/js/parity.mjs) compares the two npm packages call by call over the whole mutation corpus, the forgeries, the URI builders and parser, and the generated listing ids.

## Building and testing

```sh
cargo test                                  # unit tests, vectors, doc tests
cargo clippy --all-targets --all-features -- -D warnings
cargo check --target wasm32-unknown-unknown
cargo run --bin bundle_specs_npm            # npm package into pkg/ (needs wasm-pack and node)
cd pkg && npm install && npm test
```

Build the npm package from an APFS, ext4 or other native volume; AppleDouble (`._*`) files on exFAT break `wasm-pack`.

## License

MIT. See [LICENSE](LICENSE).
