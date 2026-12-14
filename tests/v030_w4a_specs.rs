use pubky_market_specs::traits::Validatable;
use pubky_market_specs::{
    bitcoin_rail_discount_minor, collection_uri_builder, listing_uri_builder, quote_shipping,
    quote_shipping_v2, shipping_profile_uri_builder, shop_uri_builder, ParsedUri,
    PubkyMarketCollection, PubkyMarketCollectionRule, PubkyMarketListing,
    PubkyMarketListingStockDisplay, PubkyMarketObject, PubkyMarketShippingProfile,
    PubkyMarketShippingQuoteError, PubkyMarketShippingRate, PubkyMarketShippingZone,
    PubkyMarketShop, PubkyMarketShopAnnouncement, Resource,
};
use serde::Deserialize;
use serde_json::{json, Value};

const OWNER: &str = "operrr8wsbpr3ue9d4qj41ge1kcc6r7fdiy6o3ugjrrhi4y77rdo";

/// Exact v0.2.0 closed-world `pricing` enum (`free | flat | per_item` only).
#[derive(Deserialize, Debug)]
#[serde(tag = "pricing", rename_all = "snake_case")]
#[allow(dead_code)]
enum ShippingRateV020 {
    #[serde(rename_all = "camelCase")]
    Free {
        rate_id: String,
        label: String,
        estimated_min_days: i64,
        estimated_max_days: i64,
    },
    #[serde(rename_all = "camelCase")]
    Flat {
        rate_id: String,
        label: String,
        amount_minor: i64,
        estimated_min_days: i64,
        estimated_max_days: i64,
    },
    #[serde(rename_all = "camelCase")]
    PerItem {
        rate_id: String,
        label: String,
        first_minor: i64,
        additional_minor: i64,
        estimated_min_days: i64,
        estimated_max_days: i64,
    },
}

#[test]
fn v020_readers_fail_closed_on_threshold_rates_and_fg8_stacking_holds() {
    let flat_free = PubkyMarketShippingRate::FlatFreeOver {
        rate_id: "std".into(),
        label: "Standard".into(),
        amount_minor: 799,
        free_over_minor: 5000,
        estimated_min_days: 3,
        estimated_max_days: 7,
    };
    let per_free = PubkyMarketShippingRate::PerItemFreeOver {
        rate_id: "per".into(),
        label: "Per Item".into(),
        first_minor: 499,
        additional_minor: 250,
        free_over_minor: 7500,
        estimated_min_days: 3,
        estimated_max_days: 7,
    };
    let legacy_flat = PubkyMarketShippingRate::Flat {
        rate_id: "legacy".into(),
        label: "Flat".into(),
        amount_minor: 999,
        estimated_min_days: 2,
        estimated_max_days: 5,
    };

    assert!(
        serde_json::from_str::<ShippingRateV020>(&serde_json::to_string(&flat_free).unwrap())
            .is_err()
    );
    assert!(
        serde_json::from_str::<ShippingRateV020>(&serde_json::to_string(&per_free).unwrap())
            .is_err()
    );
    assert!(serde_json::from_str::<ShippingRateV020>(
        &serde_json::to_string(&legacy_flat).unwrap()
    )
    .is_ok());

    let profile = PubkyMarketShippingProfile {
        schema_version: 1,
        record_type: "shipping_profile".into(),
        owner_pubky: OWNER.into(),
        revision: 1,
        created_at: "2026-12-14T10:00:00Z".into(),
        updated_at: "2026-12-14T10:00:00Z".into(),
        profile_id: "us_free_over".into(),
        name: "US Free Over".into(),
        currency: "USD".into(),
        exponent: 2,
        origins: vec!["US".into()],
        excluded_countries: vec![],
        zones: vec![PubkyMarketShippingZone {
            zone_id: "us".into(),
            name: "US".into(),
            countries: vec!["US".into()],
            rest_of_world: false,
            rates: vec![flat_free, per_free, legacy_flat],
        }],
        source: None,
    };
    let blob = serde_json::to_vec(&profile).unwrap();
    let uri = shipping_profile_uri_builder(OWNER.into(), "us_free_over".into());
    let PubkyMarketObject::ShippingProfile(parsed) =
        PubkyMarketObject::from_uri(&uri, &blob).unwrap()
    else {
        panic!("expected ShippingProfile");
    };
    assert_eq!(parsed, profile);

    assert_eq!(
        quote_shipping(&parsed.zones, &[], "US", "std", 1),
        Err(PubkyMarketShippingQuoteError::SubtotalRequired)
    );
    assert_eq!(
        quote_shipping(&parsed.zones, &[], "US", "per", 2),
        Err(PubkyMarketShippingQuoteError::SubtotalRequired)
    );
    assert_eq!(
        quote_shipping(&parsed.zones, &[], "US", "legacy", 1)
            .unwrap()
            .amount_minor,
        999
    );

    let (post_a, post_b) = (6000 - 1500, 6000 - 1000);
    let ship_a = quote_shipping_v2(&parsed.zones, &[], "US", "std", 1, post_a)
        .unwrap()
        .amount_minor;
    let ship_b = quote_shipping_v2(&parsed.zones, &[], "US", "std", 1, post_b)
        .unwrap()
        .amount_minor;
    assert_eq!((ship_a, ship_b), (799, 0));
    let merch = post_a + post_b;
    let btc_discount = bitcoin_rail_discount_minor(merch, 500).unwrap();
    assert_eq!(
        (btc_discount, (merch - btc_discount) + ship_a + ship_b),
        (475, 9824)
    );
}

#[test]
fn collection_round_trips_through_uri_parser_and_object_dispatch() {
    let uri = collection_uri_builder(OWNER.into(), "vault".into());
    assert_eq!(
        uri,
        format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/collections/vault.json")
    );
    let parsed_uri = ParsedUri::try_from(uri.as_str()).unwrap();
    assert_eq!(parsed_uri.resource, Resource::Collection("vault".into()));
    assert_eq!(
        parsed_uri.resource.to_string(),
        "marketplace/v1/collections"
    );
    assert_eq!(parsed_uri.try_to_uri_str().unwrap(), uri);

    let collection = PubkyMarketCollection::new(
        OWNER.into(),
        2,
        "2026-12-01T00:00:00Z".into(),
        "2026-12-14T00:00:00Z".into(),
        "vault".into(),
        "The Vault".into(),
        "Curated archive pieces.".into(),
        vec![],
        None,
    )
    .with_slug(Some("the-vault".into()))
    .with_sort_order(Some(1))
    .with_rule(Some(PubkyMarketCollectionRule::Tags {
        tags: vec!["vintage".into(), "archive".into()],
    }));

    let blob = serde_json::to_vec(&collection).unwrap();
    let PubkyMarketObject::Collection(loaded) = PubkyMarketObject::from_uri(&uri, &blob).unwrap()
    else {
        panic!("expected Collection");
    };
    assert_eq!(loaded, collection);
}

#[test]
fn collection_rejects_cover_traversal_owner_mismatch_and_sub_millisecond_regression() {
    const SELLER_B: &str = "pxnu33x7jtpx9ar1ytsi4yxbp6a5o36gwhffs8zoxmbuptici1jy";
    // Same decoded 32-byte key as OWNER (unused trailing bits differ).
    const OWNER_ALIAS: &str = "operrr8wsbpr3ue9d4qj41ge1kcc6r7fdiy6o3ugjrrhi4y77rdt";
    // Distinct 32-byte key one data bit away from OWNER.
    const OWNER_NEIGHBOUR: &str = "operrr8wsbpr3ue9d4qj41ge1kcc6r7fdiy6o3ugjrrhi4y77rdy";

    let uri_a = collection_uri_builder(OWNER.into(), "vault".into());

    // 1. Cover URI path traversal escaping /pub/pubky.app/marketplace/v1/
    for bad_cover in [
        format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/../../files/item"),
        format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/media/../../../files/item"),
        format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/./media/cover"),
        format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/media/../shop.json"),
        format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/media//cover"),
        format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/media/"),
    ] {
        let traversed = PubkyMarketCollection::new(
            OWNER.into(),
            1,
            "2026-01-01T00:00:00Z".into(),
            "2026-01-01T00:00:00Z".into(),
            "vault".into(),
            "The Vault".into(),
            "Curated archive pieces.".into(),
            vec![],
            Some(bad_cover.clone()),
        );
        let blob = serde_json::to_vec(&traversed).unwrap();
        assert!(
            PubkyMarketObject::from_uri(&uri_a, &blob).is_err(),
            "expected traversal cover URI to fail: {bad_cover}"
        );
    }

    // Shop avatar/banner, listing media/digitalLock, and drop media also reject path traversal.
    let mut shop_json: Value =
        serde_json::from_str(include_str!("../test-vectors/seeds/shop.json")).unwrap();
    shop_json["avatarUrl"] = json!(format!(
        "pubky://{OWNER}/pub/pubky.app/marketplace/v1/../../files/item"
    ));
    assert!(PubkyMarketObject::from_uri(
        shop_uri_builder(OWNER.into()),
        &serde_json::to_vec(&shop_json).unwrap()
    )
    .is_err());

    let mut listing_json: Value = serde_json::from_str(include_str!(
        "../test-vectors/seeds/listing-digital-lock.json"
    ))
    .unwrap();
    let listing_id = listing_json["listingId"].as_str().unwrap().to_string();
    let mut bad_media_listing = listing_json.clone();
    bad_media_listing["media"][0]["url"] = json!(format!(
        "pubky://{OWNER}/pub/pubky.app/marketplace/v1/media/../../../files/item"
    ));
    assert!(PubkyMarketObject::from_uri(
        listing_uri_builder(OWNER.into(), listing_id.clone()),
        &serde_json::to_vec(&bad_media_listing).unwrap()
    )
    .is_err());
    listing_json["digitalLock"]["policyUri"] = json!(format!(
        "pubky://{OWNER}/pub/locks.app/../../pubky.app/files/item.json"
    ));
    assert!(PubkyMarketObject::from_uri(
        listing_uri_builder(OWNER.into(), listing_id),
        &serde_json::to_vec(&listing_json).unwrap()
    )
    .is_err());

    // 2. Collection URI owner must match collection.ownerPubky via same_pubky.
    let seller_b_collection = PubkyMarketCollection::new(
        SELLER_B.into(),
        1,
        "2026-01-01T00:00:00Z".into(),
        "2026-01-01T00:00:00Z".into(),
        "vault".into(),
        "The Vault".into(),
        "Curated archive pieces.".into(),
        vec![],
        None,
    );
    let err =
        PubkyMarketObject::from_uri(&uri_a, &serde_json::to_vec(&seller_b_collection).unwrap())
            .unwrap_err();
    assert!(
        err.contains("ownerPubky must match the collection path's owner"),
        "{err}"
    );

    let mut neighbour_collection = seller_b_collection.clone();
    neighbour_collection.owner_pubky = OWNER_NEIGHBOUR.into();
    assert!(PubkyMarketObject::from_uri(
        &uri_a,
        &serde_json::to_vec(&neighbour_collection).unwrap()
    )
    .is_err());

    let mut alias_collection = seller_b_collection.clone();
    alias_collection.owner_pubky = OWNER_ALIAS.into();
    assert!(
        PubkyMarketObject::from_uri(&uri_a, &serde_json::to_vec(&alias_collection).unwrap())
            .is_ok()
    );

    // 3. Sub-millisecond timestamp precision preserved when ordering createdAt / updatedAt.
    let regressed = PubkyMarketCollection::new(
        OWNER.into(),
        1,
        "2026-01-01T00:00:00.0009Z".into(),
        "2026-01-01T00:00:00.0001Z".into(),
        "vault".into(),
        "The Vault".into(),
        "Curated archive pieces.".into(),
        vec![],
        None,
    );
    let err =
        PubkyMarketObject::from_uri(&uri_a, &serde_json::to_vec(&regressed).unwrap()).unwrap_err();
    assert!(
        err.contains("updatedAt must not precede createdAt"),
        "{err}"
    );

    let ordered = PubkyMarketCollection::new(
        OWNER.into(),
        1,
        "2026-01-01T00:00:00.0001Z".into(),
        "2026-01-01T00:00:00.0009Z".into(),
        "vault".into(),
        "The Vault".into(),
        "Curated archive pieces.".into(),
        vec![],
        None,
    );
    assert!(PubkyMarketObject::from_uri(&uri_a, &serde_json::to_vec(&ordered).unwrap()).is_ok());
}

#[test]
fn shop_announcement_and_listing_stock_controls_round_trip_and_drop_deferred_fg10() {
    let mut shop_json: Value =
        serde_json::from_str(include_str!("../test-vectors/seeds/shop.json")).unwrap();
    shop_json["announcement"] = json!({
        "text": "Free US shipping over $50",
        "href": "/shipping",
        "updatedAt": "2026-12-14T00:00:00Z"
    });
    let shop_bytes = serde_json::to_vec(&shop_json).unwrap();
    let PubkyMarketObject::Shop(shop) =
        PubkyMarketObject::from_uri(shop_uri_builder(OWNER.into()), &shop_bytes).unwrap()
    else {
        panic!("expected Shop");
    };
    assert_eq!(
        shop.announcement,
        Some(PubkyMarketShopAnnouncement {
            text: "Free US shipping over $50".into(),
            href: Some("/shipping".into()),
            updated_at: "2026-12-14T00:00:00Z".into(),
        })
    );
    assert_eq!(
        <PubkyMarketShop as Validatable>::try_from(&shop_bytes, "").unwrap(),
        shop
    );

    let mut listing_json: Value =
        serde_json::from_str(include_str!("../test-vectors/seeds/listing-fixed.json")).unwrap();
    let listing_id = listing_json["listingId"].as_str().unwrap().to_string();
    listing_json["maxQuantityPerOrder"] = json!(2);
    listing_json["stockDisplay"] = json!("bands");
    listing_json["compareAtPrice"] =
        json!({ "amountMinor": 15000, "currency": "USD", "exponent": 2 });
    let listing_bytes = serde_json::to_vec(&listing_json).unwrap();
    let uri = listing_uri_builder(OWNER.into(), listing_id.clone());
    let PubkyMarketObject::Listing(listing) =
        PubkyMarketObject::from_uri(&uri, &listing_bytes).unwrap()
    else {
        panic!("expected Listing");
    };
    assert_eq!(listing.max_quantity_per_order, Some(2));
    assert_eq!(
        listing.stock_display,
        Some(PubkyMarketListingStockDisplay::Bands)
    );
    let reserialized: Value = serde_json::to_value(&*listing).unwrap();
    assert!(reserialized.get("compareAtPrice").is_none());
    assert_eq!(reserialized["maxQuantityPerOrder"], 2);
    assert_eq!(reserialized["stockDisplay"], "bands");
    assert_eq!(
        <PubkyMarketListing as Validatable>::try_from(&listing_bytes, &listing_id).unwrap(),
        *listing
    );
}

#[cfg(feature = "openapi")]
#[test]
fn openapi_schemas_include_v030_w4a_fields_and_exclude_deferred_fg10() {
    use utoipa::PartialSchema;

    let rate_text = serde_json::to_value(PubkyMarketShippingRate::schema())
        .unwrap()
        .to_string();
    for needle in ["flat_free_over", "per_item_free_over", "freeOverMinor"] {
        assert!(rate_text.contains(needle), "missing {needle}: {rate_text}");
    }

    let col_props =
        serde_json::to_value(PubkyMarketCollection::schema()).unwrap()["properties"].clone();
    for key in ["slug", "sortOrder", "rule", "listingIds"] {
        assert!(col_props.get(key).is_some(), "collection missing {key}");
    }
    let rule_schema = serde_json::to_value(PubkyMarketCollectionRule::schema()).unwrap();
    let rule_variants = rule_schema["oneOf"].as_array().unwrap();
    assert_eq!(rule_variants.len(), 2);
    for variant in rule_variants {
        assert_eq!(
            variant["additionalProperties"],
            json!(false),
            "collection rule variant must set additionalProperties: false: {variant}"
        );
    }
    let rule_text = rule_schema.to_string();
    assert!(rule_text.contains("listing_ids") && rule_text.contains("tags"));

    let shop_props = serde_json::to_value(PubkyMarketShop::schema()).unwrap()["properties"].clone();
    assert!(shop_props.get("announcement").is_some());
    let ann_props =
        serde_json::to_value(PubkyMarketShopAnnouncement::schema()).unwrap()["properties"].clone();
    for key in ["text", "href", "updatedAt"] {
        assert!(ann_props.get(key).is_some(), "announcement missing {key}");
    }

    let list_props =
        serde_json::to_value(PubkyMarketListing::schema()).unwrap()["properties"].clone();
    assert!(list_props.get("maxQuantityPerOrder").is_some());
    assert!(list_props.get("stockDisplay").is_some());
    assert!(list_props.get("compareAtPrice").is_none());
}
