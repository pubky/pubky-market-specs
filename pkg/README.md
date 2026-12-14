# pubky-market-specs

Data formats for Pubky Market: shops, listings, drops, reviews, review responses, the private watchlist and order receipts, and their attestations. Built from the Rust crate of the same name with WebAssembly; synchronous, no initialization step.

Records keep the paths and JSON of the marketplace records in `pubky-app-specs` `0.6.2-marketplace.16`.

```js
import { buildReview, buildMarketUri, verifyPurchaseAttestation } from "pubky-market-specs";

const { review, meta } = buildReview(ownerPubky, reviewJson);
// meta.id, meta.path, meta.url; review.toJson() is the record to write
const listingUri = buildMarketUri(sellerPubky, "listing", listingId);
const claims = verifyPurchaseAttestation(reviewJson);
```

- `buildShop`, `buildListing`, `buildCollection`, `buildReview`, `buildReviewResponse`, `buildWatchlist`, `buildOrderReceipt`, `buildDrop`, `buildShippingProfile`: `(ownerPubky, record) -> { <record>, meta }`. Each sanitizes and validates the record and derives its ID where it has one.
- `buildMarketUri(ownerPubky, kind, id?)` for `shop`, `listing`, `collection`, `drop`, `review`, `review_response`, `watchlist`, `order_receipt`, `shipping_profile`, `attestor_profile`, `attestor_annotation`; concatenates without validating, as the `pubky-app-specs` builders do.
- `parseMarketUri(uri)`: `{ user_id, resource, resource_id }` for Market records, resource `unknown` for other `pubky.app` paths.
- Shipping: `quoteShippingV2(zones, excludedCountries, destination, rateId, units, groupSubtotalMinor)` and `quoteAllShippingRatesV2(zones, excludedCountries, destination, units, groupSubtotalMinor)` price one shipping group from a profile's or listing's zones including `flat_free_over` and `per_item_free_over` thresholds (`FG8 = a`, evaluated per group on post-coupon merchandise subtotal before Bitcoin-rail discount); `bitcoinRailDiscountMinor(postCouponMerchandiseMinor, bitcoinDiscountBps)` computes the exact integer floor discount on merchandise only; legacy `quoteShipping` and `quoteAllShippingRates` fail closed (`SHIPPING_SUBTOTAL_REQUIRED`) on threshold rates; `legacyShippingOption(zones, currency, exponent, id, label)` returns the `shippingOptions` entry older readers price a listing with.
- Attestations: `parsePurchaseAttestation`, `verifyPurchaseAttestation`, `itemCountKey`, `sellerRatingKey`, `priceDecade`, `priceWeight`, `parseOrderReceiptAttestation`, `verifyOrderReceiptAttestation`, `parseDropEditionAttestation`, `verifyDropEditionAttestation`.
- Attestor records: `verifyAttestorProfile(uri, json)`, `verifyAttestorAnnotation(uri, json)`.
- Record classes with `fromJson` / `toJson`: `PubkyMarketShop`, `PubkyMarketListing`, `PubkyMarketCollection`, `PubkyMarketDrop`, `PubkyMarketReview`, `PubkyMarketReviewResponse`, `PubkyMarketWatchlist`, `PubkyMarketOrderReceipt`, `PubkyMarketShippingProfile`.

Specification: <https://github.com/pubky/pubky-market-specs/blob/main/SPEC.md>

MIT licensed.
