use crate::traits::{HasIdPath, HasPath, HashId, TimestampId, Validatable};
use crate::*;
use serde_wasm_bindgen::{from_value, to_value};
use wasm_bindgen::prelude::*;

/// Each `build*` function:
/// - Accepts the record as a plain camelCase JSON object and the owner's pubky.
/// - Sanitizes and validates the record.
/// - Derives the ID where the record has one.
/// - Returns the record with its `meta` (`id`, `path`, `url`), or a descriptive error.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct Meta {
    /// The unique ID for this object (empty if none)
    id: String,
    /// The final path
    path: String,
    /// The final url
    url: String,
}

#[wasm_bindgen]
impl Meta {
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.id.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn path(&self) -> String {
        self.path.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn url(&self) -> String {
        self.url.clone()
    }
}

impl Meta {
    fn from_object(object_id: Option<&str>, owner: &PubkyId, path: String) -> Self {
        Self {
            id: object_id.unwrap_or_default().to_string(),
            url: format!("{}{}{}", PROTOCOL, owner, path),
            path,
        }
    }
}

/// Generates a result struct holding one record and its `meta`, with getters.
/// A struct per `build*` function gives the generated TypeScript precise types.
macro_rules! result_struct {
    ($struct_name:ident, $field_name:ident, $field_type:ty) => {
        #[wasm_bindgen]
        pub struct $struct_name {
            $field_name: $field_type,
            meta: Meta,
        }

        #[wasm_bindgen]
        impl $struct_name {
            #[wasm_bindgen(getter)]
            pub fn $field_name(&self) -> $field_type {
                self.$field_name.clone()
            }

            #[wasm_bindgen(getter)]
            pub fn meta(&self) -> Meta {
                self.meta.clone()
            }
        }
    };
}

result_struct!(ShopResult, shop, PubkyMarketShop);
result_struct!(ListingResult, listing, PubkyMarketListing);
result_struct!(ReviewResult, review, PubkyMarketReview);
result_struct!(
    ReviewResponseResult,
    review_response,
    PubkyMarketReviewResponse
);
result_struct!(WatchlistResult, watchlist, PubkyMarketWatchlist);
result_struct!(OrderReceiptResult, order_receipt, PubkyMarketOrderReceipt);
result_struct!(DropResult, drop, PubkyMarketDrop);
result_struct!(CollectionResult, collection, PubkyMarketCollection);
result_struct!(
    ShippingProfileResult,
    shipping_profile,
    PubkyMarketShippingProfile
);

fn owner(owner_pubky: &str) -> Result<PubkyId, String> {
    PubkyId::try_from(owner_pubky)
}

/// Builds a shop record (singleton at `/pub/pubky.app/marketplace/v1/shop.json`).
#[wasm_bindgen(js_name = buildShop)]
pub fn build_shop(owner_pubky: &str, shop: JsValue) -> Result<ShopResult, String> {
    let owner = owner(owner_pubky)?;
    let shop: PubkyMarketShop = from_value(shop).map_err(|e| e.to_string())?;
    let shop = shop.sanitize();
    shop.validate(None)?;

    let meta = Meta::from_object(None, &owner, PubkyMarketShop::create_path());
    Ok(ShopResult { shop, meta })
}

/// Builds a listing record. A fresh timestamp ID is generated and written
/// into the record's `listingId`.
#[wasm_bindgen(js_name = buildListing)]
pub fn build_listing(owner_pubky: &str, listing: JsValue) -> Result<ListingResult, String> {
    let owner = owner(owner_pubky)?;
    let listing: PubkyMarketListing = from_value(listing).map_err(|e| e.to_string())?;
    let mut listing = listing.sanitize();

    let listing_id = listing.create_id();
    listing.listing_id = listing_id.clone();
    listing.validate(Some(&listing_id))?;

    let path = PubkyMarketListing::create_path(&listing_id);
    let meta = Meta::from_object(Some(&listing_id), &owner, path);
    Ok(ListingResult { listing, meta })
}

/// Builds a review record. The hash ID is derived from the reviewed listing
/// URI, subject, role and (when present) `orderRef`, and written into the
/// record's `reviewId`. Throws when `subjectPubky` names the same key as the
/// record's `ownerPubky` or as `owner_pubky`, in any spelling.
#[wasm_bindgen(js_name = buildReview)]
pub fn build_review(owner_pubky: &str, review: JsValue) -> Result<ReviewResult, String> {
    let owner = owner(owner_pubky)?;
    let review: PubkyMarketReview = from_value(review).map_err(|e| e.to_string())?;
    let mut review = review.sanitize();

    let review_id = review.create_id();
    review.review_id = review_id.clone();
    review.validate(Some(&review_id))?;
    if crate::models::marketplace::same_pubky(&owner, &review.subject_pubky) {
        return Err("Validation Error: subjectPubky must not equal the review path's owner".into());
    }

    let path = PubkyMarketReview::create_path(&review_id);
    let meta = Meta::from_object(Some(&review_id), &owner, path);
    Ok(ReviewResult { review, meta })
}

/// Builds a review-response record. The path ID equals the subject review's
/// ID carried in the record's `reviewId`.
#[wasm_bindgen(js_name = buildReviewResponse)]
pub fn build_review_response(
    owner_pubky: &str,
    response: JsValue,
) -> Result<ReviewResponseResult, String> {
    let owner = owner(owner_pubky)?;
    let response: PubkyMarketReviewResponse = from_value(response).map_err(|e| e.to_string())?;
    let response = response.sanitize();

    let review_id = response.review_id.clone();
    response.validate(Some(&review_id))?;

    let path = PubkyMarketReviewResponse::create_path(&review_id);
    let meta = Meta::from_object(Some(&review_id), &owner, path);
    Ok(ReviewResponseResult {
        review_response: response,
        meta,
    })
}

/// Builds the private watchlist document. Its path lives under
/// `/priv/pubky.app/`: only the owner's authenticated sessions can read or
/// write it.
#[wasm_bindgen(js_name = buildWatchlist)]
pub fn build_watchlist(owner_pubky: &str, watchlist: JsValue) -> Result<WatchlistResult, String> {
    let owner = owner(owner_pubky)?;
    let watchlist: PubkyMarketWatchlist = from_value(watchlist).map_err(|e| e.to_string())?;
    let watchlist = watchlist.sanitize();
    watchlist.validate(None)?;

    let meta = Meta::from_object(None, &owner, PubkyMarketWatchlist::create_path());
    Ok(WatchlistResult { watchlist, meta })
}

/// Builds a private order receipt. The path ID equals the record's
/// `receiptId` (the transaction service's receipt UUID); the path lives under
/// `/priv/pubky.app/`.
#[wasm_bindgen(js_name = buildOrderReceipt)]
pub fn build_order_receipt(
    owner_pubky: &str,
    receipt: JsValue,
) -> Result<OrderReceiptResult, String> {
    let owner = owner(owner_pubky)?;
    let receipt: PubkyMarketOrderReceipt = from_value(receipt).map_err(|e| e.to_string())?;
    let receipt = receipt.sanitize();

    let receipt_id = receipt.receipt_id.clone();
    receipt.validate(Some(&receipt_id))?;

    let path = PubkyMarketOrderReceipt::create_path(&receipt_id);
    let meta = Meta::from_object(Some(&receipt_id), &owner, path);
    Ok(OrderReceiptResult {
        order_receipt: receipt,
        meta,
    })
}

/// Builds a drop record. The path ID equals the record's `dropId` (a
/// marketplace entity id chosen by the seller); the path is public so
/// indexers can read the drop.
#[wasm_bindgen(js_name = buildDrop)]
pub fn build_drop(owner_pubky: &str, drop: JsValue) -> Result<DropResult, String> {
    let owner = owner(owner_pubky)?;
    let drop: PubkyMarketDrop = from_value(drop).map_err(|e| e.to_string())?;
    let drop = drop.sanitize();

    let drop_id = drop.drop_id.clone();
    drop.validate(Some(&drop_id))?;

    let path = PubkyMarketDrop::create_path(&drop_id);
    let meta = Meta::from_object(Some(&drop_id), &owner, path);
    Ok(DropResult { drop, meta })
}

/// Builds a collection record. The path ID equals the record's `collectionId`
/// (a marketplace entity id chosen by the seller), written at
/// `/pub/pubky.app/marketplace/v1/collections/<collectionId>.json`. Throws
/// when `collection.ownerPubky` does not name the same key as `owner_pubky`
/// (compared by decoded key bytes, so alias spellings of the same key match).
#[wasm_bindgen(js_name = buildCollection)]
pub fn build_collection(
    owner_pubky: &str,
    collection: JsValue,
) -> Result<CollectionResult, String> {
    let owner = owner(owner_pubky)?;
    let collection: PubkyMarketCollection = from_value(collection).map_err(|e| e.to_string())?;
    let collection = collection.sanitize();

    let collection_id = collection.collection_id.clone();
    collection.validate(Some(&collection_id))?;
    if !crate::models::marketplace::same_pubky(&owner, &collection.owner_pubky) {
        return Err("Validation Error: ownerPubky must match the collection path's owner".into());
    }

    let path = PubkyMarketCollection::create_path(&collection_id);
    let meta = Meta::from_object(Some(&collection_id), &owner, path);
    Ok(CollectionResult { collection, meta })
}

/// Builds a shipping profile record. The path ID equals the record's
/// `profileId` (a marketplace entity id chosen by the seller).
#[wasm_bindgen(js_name = buildShippingProfile)]
pub fn build_shipping_profile(
    owner_pubky: &str,
    shipping_profile: JsValue,
) -> Result<ShippingProfileResult, String> {
    let owner = owner(owner_pubky)?;
    let profile: PubkyMarketShippingProfile =
        from_value(shipping_profile).map_err(|e| e.to_string())?;
    let shipping_profile = profile.sanitize();

    let profile_id = shipping_profile.profile_id.clone();
    shipping_profile.validate(Some(&profile_id))?;

    let path = PubkyMarketShippingProfile::create_path(&profile_id);
    let meta = Meta::from_object(Some(&profile_id), &owner, path);
    Ok(ShippingProfileResult {
        shipping_profile,
        meta,
    })
}

fn zones_from(zones: JsValue) -> Result<Vec<PubkyMarketShippingZone>, String> {
    from_value(zones).map_err(|e| format!("Error parsing shipping zones: {e}"))
}

fn countries_from(countries: JsValue) -> Result<Vec<String>, String> {
    if countries.is_undefined() || countries.is_null() {
        return Ok(Vec::new());
    }
    from_value(countries).map_err(|e| format!("Error parsing excluded countries: {e}"))
}

/// Quotes one shipping group of `units` units to `destination` (an uppercase
/// ISO 3166-1 alpha-2 code) under the rate `rateId` of the zone that serves
/// it. `zones` is a profile's or listing's zone array and `excludedCountries`
/// the profile's excluded countries (or undefined). Returns the quote
/// (`zoneId`, `rateId`, `label`, `amountMinor`, `estimatedMinDays`,
/// `estimatedMaxDays`) or throws the stable error code
/// (`SHIPPING_UNAVAILABLE_TO_COUNTRY`, `UNKNOWN_SHIPPING_RATE`,
/// `INVALID_DESTINATION`, `INVALID_QUANTITY`, `SHIPPING_SUBTOTAL_REQUIRED`,
/// `INVALID_SHIPPING_RATE`, `SHIPPING_OVERFLOW`).
#[wasm_bindgen(js_name = quoteShipping)]
pub fn quote_shipping_js(
    zones: JsValue,
    excluded_countries: JsValue,
    destination: &str,
    rate_id: &str,
    #[wasm_bindgen(unchecked_param_type = "number")] units: JsValue,
) -> Result<JsValue, String> {
    let quote = quote_shipping(
        &zones_from(zones)?,
        &countries_from(excluded_countries)?,
        destination,
        rate_id,
        js_safe_i64(&units),
    )
    .map_err(|e| e.code().to_string())?;
    to_value(&quote).map_err(|e| e.to_string())
}

/// Quotes every rate of the zone that serves `destination`, in the zone's
/// order. Throws the same codes as `quoteShipping`.
#[wasm_bindgen(js_name = quoteAllShippingRates)]
pub fn quote_all_shipping_rates_js(
    zones: JsValue,
    excluded_countries: JsValue,
    destination: &str,
    #[wasm_bindgen(unchecked_param_type = "number")] units: JsValue,
) -> Result<JsValue, String> {
    let quotes = quote_all_shipping_rates(
        &zones_from(zones)?,
        &countries_from(excluded_countries)?,
        destination,
        js_safe_i64(&units),
    )
    .map_err(|e| e.code().to_string())?;
    to_value(&quotes).map_err(|e| e.to_string())
}

/// Quotes one shipping group of `units` units to `destination` (an uppercase
/// ISO 3166-1 alpha-2 code) under the rate `rateId` of the zone that serves
/// it, evaluating `freeOverMinor` thresholds per shipping group on
/// `groupSubtotalMinor` (`FG8 = a`: post-coupon merchandise subtotal, before
/// any Bitcoin-rail discount). Throws the stable error code
/// (`SHIPPING_UNAVAILABLE_TO_COUNTRY`, `UNKNOWN_SHIPPING_RATE`,
/// `INVALID_DESTINATION`, `INVALID_QUANTITY`, `INVALID_SUBTOTAL`,
/// `INVALID_SHIPPING_RATE`, `SHIPPING_OVERFLOW`).
#[wasm_bindgen(js_name = quoteShippingV2)]
pub fn quote_shipping_v2_js(
    zones: JsValue,
    excluded_countries: JsValue,
    destination: &str,
    rate_id: &str,
    #[wasm_bindgen(unchecked_param_type = "number")] units: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number")] group_subtotal_minor: JsValue,
) -> Result<JsValue, String> {
    let quote = quote_shipping_v2(
        &zones_from(zones)?,
        &countries_from(excluded_countries)?,
        destination,
        rate_id,
        js_safe_i64(&units),
        js_safe_i64(&group_subtotal_minor),
    )
    .map_err(|e| e.code().to_string())?;
    to_value(&quote).map_err(|e| e.to_string())
}

/// Quotes every rate of the zone that serves `destination`, in the zone's
/// order, evaluating `freeOverMinor` thresholds per shipping group on
/// `groupSubtotalMinor` (`FG8 = a`: post-coupon merchandise subtotal, before
/// any Bitcoin-rail discount). Throws the same codes as `quoteShippingV2`.
#[wasm_bindgen(js_name = quoteAllShippingRatesV2)]
pub fn quote_all_shipping_rates_v2_js(
    zones: JsValue,
    excluded_countries: JsValue,
    destination: &str,
    #[wasm_bindgen(unchecked_param_type = "number")] units: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number")] group_subtotal_minor: JsValue,
) -> Result<JsValue, String> {
    let quotes = quote_all_shipping_rates_v2(
        &zones_from(zones)?,
        &countries_from(excluded_countries)?,
        destination,
        js_safe_i64(&units),
        js_safe_i64(&group_subtotal_minor),
    )
    .map_err(|e| e.code().to_string())?;
    to_value(&quotes).map_err(|e| e.to_string())
}

/// Computes the instant Bitcoin-rail discount (`FG8 = a`):
/// `floor(postCouponMerchandiseMinor * bitcoinDiscountBps / 10_000)` using
/// exact 128-bit integer arithmetic. Applies strictly to post-coupon
/// merchandise and never to shipping. Throws `INVALID_SUBTOTAL` or
/// `INVALID_DISCOUNT_BPS` on out-of-range or non-number inputs.
#[wasm_bindgen(js_name = bitcoinRailDiscountMinor)]
pub fn bitcoin_rail_discount_minor_js(
    #[wasm_bindgen(unchecked_param_type = "number")] post_coupon_merchandise_minor: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number")] bitcoin_discount_bps: JsValue,
) -> Result<f64, String> {
    let discount = bitcoin_rail_discount_minor(
        js_safe_i64(&post_coupon_merchandise_minor),
        js_safe_i64(&bitcoin_discount_bps),
    )
    .map_err(|e| e.code().to_string())?;
    Ok(discount as f64)
}

/// The single `shippingOptions` entry written beside zones so readers that
/// predate them still parse the listing. `currency` and `exponent` are the
/// zones' asset.
#[wasm_bindgen(js_name = legacyShippingOption)]
pub fn legacy_shipping_option_js(
    zones: JsValue,
    currency: &str,
    exponent: f64,
    option_id: &str,
    label: &str,
) -> Result<JsValue, String> {
    if exponent.fract() != 0.0 || !(0.0..=18.0).contains(&exponent) {
        return Err("Validation Error: exponent must be an integer from 0 to 18".into());
    }
    let exponent = exponent as i64;
    let asset = PubkyMarketMoney {
        amount_minor: 0,
        currency: currency.to_string(),
        exponent,
    };
    let option = legacy_shipping_option(&zones_from(zones)?, &asset, option_id, label)?;
    to_value(&option).map_err(|e| e.to_string())
}

/// Converts a JS value to a safe `i64` only when it is an actual JS `number`
/// (rejecting `null`, `undefined`, strings, booleans, objects, and BigInts
/// rather than coercing via `ToNumber`). Non-numbers and non-finite /
/// fractional / out-of-safe-range numbers map to `i64::MIN` so native
/// validation rejects them at the exact step (`InvalidQuantity` /
/// `InvalidSubtotal` / `InvalidDiscountBps`) with identical error precedence
/// across Rust and JS.
fn js_safe_i64(value: &JsValue) -> i64 {
    match value.as_f64() {
        Some(n)
            if n.is_finite()
                && n.fract() == 0.0
                && (-9_007_199_254_740_991.0..=9_007_199_254_740_991.0).contains(&n) =>
        {
            n as i64
        }
        _ => i64::MIN,
    }
}

/// Builds the `pubky://` URI of a Market record exactly as the per-kind
/// builders of `pubky-app-specs` do: the owner and id are concatenated
/// without validation, an empty id builds the collection path, and a missing
/// id is an error.
///
/// `kind` is one of `shop`, `listing`, `collection`, `drop`, `review`,
/// `review_response`, `watchlist`, `order_receipt`, `shipping_profile`,
/// `attestor_profile`, `attestor_annotation`.
/// Singletons (`shop`, `watchlist`, `attestor_profile`) ignore `id`; every
/// other kind takes the listing, collection, drop, review, receipt or
/// shipping profile id, or the annotation's order reference.
#[wasm_bindgen(js_name = buildMarketUri)]
pub fn build_market_uri(
    owner_pubky: String,
    kind: &str,
    id: Option<String>,
) -> Result<String, String> {
    let with_id = |build: fn(String, String) -> String| match &id {
        Some(id) => Ok(build(owner_pubky.clone(), id.clone())),
        None => Err(format!("Validation Error: {kind} URIs require an id")),
    };
    match kind {
        "shop" => Ok(shop_uri_builder(owner_pubky.clone())),
        "watchlist" => Ok(watchlist_uri_builder(owner_pubky.clone())),
        "attestor_profile" => Ok(attestor_profile_uri_builder(owner_pubky.clone())),
        "listing" => with_id(listing_uri_builder),
        "collection" => with_id(collection_uri_builder),
        "drop" => with_id(drop_uri_builder),
        "review" => with_id(marketplace_review_uri_builder),
        "review_response" => with_id(review_response_uri_builder),
        "order_receipt" => with_id(order_receipt_uri_builder),
        "shipping_profile" => with_id(shipping_profile_uri_builder),
        "attestor_annotation" => with_id(attestor_annotation_uri_builder),
        other => Err(format!(
            "Validation Error: unknown Market URI kind '{other}'"
        )),
    }
}

/// The result of parsing a Market URI: the owner, the resource name (the
/// `Display` form of [`Resource`], e.g. `marketplace/v1/listings`) and the
/// resource id when it has one.
#[wasm_bindgen]
pub struct ParsedUriResult {
    user_id: String,
    resource: String,
    resource_id: Option<String>,
}

#[wasm_bindgen]
impl ParsedUriResult {
    #[wasm_bindgen(getter)]
    pub fn user_id(&self) -> String {
        self.user_id.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn resource(&self) -> String {
        self.resource.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn resource_id(&self) -> Option<String> {
        self.resource_id.clone()
    }
}

/// Parses a `pubky://<owner>/pub/pubky.app/...` URI. A Market record gives
/// the same result as `parse_uri` in `pubky-app-specs`; any other `pubky.app`
/// path gives the resource `unknown`.
#[wasm_bindgen(js_name = parseMarketUri)]
pub fn parse_market_uri(uri: &str) -> Result<ParsedUriResult, String> {
    let parsed = ParsedUri::try_from(uri)?;
    Ok(ParsedUriResult {
        user_id: parsed.user_id.to_string(),
        resource: parsed.resource.to_string(),
        resource_id: parsed.resource.id(),
    })
}

/// Parses and structurally validates a compact JWS purchase attestation,
/// returning its claims as a plain JSON object. Does NOT verify the
/// signature — see `verifyPurchaseAttestation`.
#[wasm_bindgen(js_name = parsePurchaseAttestation)]
pub fn parse_purchase_attestation(jws: &str) -> Result<JsValue, String> {
    let attestation = PubkyMarketPurchaseAttestation::parse(jws)?;
    to_value(&attestation.claims).map_err(|e| e.to_string())
}

/// The full local verification recipe for one review record: deserializes the
/// record (camelCase JSON), parses its embedded attestation, verifies the
/// Ed25519 signature against the `iss` pubky, and checks the claim bindings,
/// which first refuse a self-review (the same key in any spelling). Returns
/// the verified claims with wire-format snake_case keys. Whether `iss` is a
/// *trusted* attestor remains the caller's policy decision.
#[wasm_bindgen(js_name = verifyPurchaseAttestation)]
pub fn verify_purchase_attestation(review: JsValue) -> Result<JsValue, String> {
    let review: PubkyMarketReview = from_value(review).map_err(|e| e.to_string())?;
    let attestation = PubkyMarketPurchaseAttestation::verify_for_review(&review)?;
    to_value(&attestation.claims).map_err(|e| e.to_string())
}

/// The item counting key of one review record, `iss:order_ref:role:listing_owner:listing_id`:
/// runs the full verification recipe (`verifyPurchaseAttestation`), which
/// refuses a self-review, on the record (camelCase JSON) and keys it by its
/// attested order and listing. Whether `iss` is a trusted attestor remains the
/// caller's policy decision.
#[wasm_bindgen(js_name = itemCountKey)]
pub fn item_count_key(review: JsValue) -> Result<String, String> {
    let review: PubkyMarketReview = from_value(review).map_err(|e| e.to_string())?;
    let attestation = PubkyMarketPurchaseAttestation::verify_for_review(&review)?;
    Ok(review.item_count_key(&attestation)?.to_string())
}

/// The seller rating key of one review record, `iss:order_ref:role`, after
/// the same verification as `itemCountKey`, which refuses a self-review.
/// Every item review of one order shares it, so `shipping` and `communication`
/// count once per order.
#[wasm_bindgen(js_name = sellerRatingKey)]
pub fn seller_rating_key(review: JsValue) -> Result<String, String> {
    let review: PubkyMarketReview = from_value(review).map_err(|e| e.to_string())?;
    let attestation = PubkyMarketPurchaseAttestation::verify_for_review(&review)?;
    Ok(review.seller_rating_key(&attestation)?.to_string())
}

/// The 1-5 price weight of a review from its attestation's `price_decade`
/// claim (`"{CURRENCY}:{k}"`); a missing claim (`undefined` or `null`) or an
/// unknown currency weighs 1, and a malformed value throws.
#[wasm_bindgen(js_name = priceWeight)]
pub fn price_weight_js(price_decade: Option<String>) -> Result<u8, String> {
    price_weight(price_decade.as_deref())
}

/// The `price_decade` claim value for a listing unit price: `currency`,
/// `exponent` and `unitPriceMinor` (a safe-integer number or a BigInt) as
/// the listing writes them, e.g. `priceDecade("BTC", 8, 25000)` ->
/// `"BTC:4"`. Table currencies are decaded in the table's minor unit
/// (satoshis for BTC). `undefined` when there is no decade to sign.
#[wasm_bindgen(js_name = priceDecade)]
pub fn price_decade_js(
    currency: &str,
    exponent: u32,
    unit_price_minor: JsValue,
) -> Result<Option<String>, String> {
    let unit_price_minor: i64 = from_value(unit_price_minor)
        .map_err(|_| "Validation Error: unitPriceMinor must be an integer".to_string())?;
    Ok(price_decade(
        currency,
        i64::from(exponent),
        unit_price_minor,
    ))
}

/// Parses and structurally validates a compact JWS order receipt
/// attestation, returning its v1 or v2 claims as a plain JSON object with
/// the attestation's wire-format snake_case keys (`total_minor` for v1;
/// `settlement_total` and `merchandise_total` for v2). Does NOT verify the
/// signature — see `verifyOrderReceiptAttestation`.
#[wasm_bindgen(js_name = parseOrderReceiptAttestation)]
pub fn parse_order_receipt_attestation(jws: &str) -> Result<JsValue, String> {
    let attestation = PubkyMarketOrderReceiptAttestation::parse(jws)?;
    order_receipt_claims(&attestation)
}

/// The full local verification recipe for one order receipt record: parses
/// the record (camelCase JSON) against the spec, parses its embedded
/// attestation, verifies the Ed25519 signature against the `iss` pubky, and
/// checks the claim bindings. Returns the verified v1 or v2 claims with the
/// same snake_case keys. For v2, `settlement_total` is signed but is not bound
/// to a field in the receipt record. Whether `iss` is a trusted attestor
/// remains the caller's policy decision.
#[wasm_bindgen(js_name = verifyOrderReceiptAttestation)]
pub fn verify_order_receipt_attestation(receipt: JsValue) -> Result<JsValue, String> {
    let receipt: PubkyMarketOrderReceipt = from_value(receipt).map_err(|e| e.to_string())?;
    let attestation = PubkyMarketOrderReceiptAttestation::verify_for_order_receipt(&receipt)?;
    order_receipt_claims(&attestation)
}

fn order_receipt_claims(
    attestation: &PubkyMarketOrderReceiptAttestation,
) -> Result<JsValue, String> {
    match (attestation.v2_claims(), attestation.v1_claims()) {
        (Some(claims), _) => to_value(claims).map_err(|e| e.to_string()),
        (None, Some(claims)) => to_value(claims).map_err(|e| e.to_string()),
        (None, None) => Err("Validation Error: attestation carries no claims".to_string()),
    }
}

/// Parses and structurally validates a compact JWS drop edition
/// attestation, returning its claims as a plain JSON object. Does NOT
/// verify the signature — see `verifyDropEditionAttestation`.
#[wasm_bindgen(js_name = parseDropEditionAttestation)]
pub fn parse_drop_edition_attestation(jws: &str) -> Result<JsValue, String> {
    let attestation = PubkyMarketDropEditionAttestation::parse(jws)?;
    to_value(&attestation.claims).map_err(|e| e.to_string())
}

/// The full local verification recipe for one drop-order receipt record:
/// parses the record (camelCase JSON) against the spec, requires both the
/// `editionAttestation` JWS and the `drop` display object to be present,
/// verifies the Ed25519 signature against the `iss` pubky, and checks the
/// claim bindings. Returns the verified claims. Whether `iss` is a
/// *trusted* attestor remains the caller's policy decision.
#[wasm_bindgen(js_name = verifyDropEditionAttestation)]
pub fn verify_drop_edition_attestation(receipt: JsValue) -> Result<JsValue, String> {
    let receipt: PubkyMarketOrderReceipt = from_value(receipt).map_err(|e| e.to_string())?;
    let attestation =
        PubkyMarketDropEditionAttestation::verify_edition_for_order_receipt(&receipt)?;
    to_value(&attestation.claims).map_err(|e| e.to_string())
}

/// Verifies an attestor profile fetched from `uri` (its raw JSON text):
/// the URI must be an attestor profile path and the `proof` must verify
/// against the URI's owner over the canonical body. Returns the record as a
/// plain object. Whether the attestor is trusted remains the caller's
/// policy decision; a profile may only narrow that trust.
#[wasm_bindgen(js_name = verifyAttestorProfile)]
pub fn verify_attestor_profile(uri: &str, json: &str) -> Result<JsValue, String> {
    let profile = PubkyMarketAttestorProfile::from_verified_json(uri, json.as_bytes())?;
    to_value(&profile).map_err(|e| e.to_string())
}

/// Verifies an attestor annotation fetched from `uri` (its raw JSON text):
/// the URI must be an attestor annotation path, the `proof` must verify
/// against the URI's owner, and `orderRef` must equal the path ID. Returns
/// the record as a plain object.
#[wasm_bindgen(js_name = verifyAttestorAnnotation)]
pub fn verify_attestor_annotation(uri: &str, json: &str) -> Result<JsValue, String> {
    let annotation = PubkyMarketAttestorAnnotation::from_verified_json(uri, json.as_bytes())?;
    to_value(&annotation).map_err(|e| e.to_string())
}
