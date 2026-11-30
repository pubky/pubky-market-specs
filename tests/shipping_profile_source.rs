use pubky_market_specs::traits::Validatable;
use pubky_market_specs::{
    quote_shipping, shipping_profile_uri_builder, PubkyMarketObject, PubkyMarketShippingProfile,
    PubkyMarketShippingProfileSource, PubkyMarketShippingRate, PubkyMarketShippingZone,
};
use serde_json::{json, Value};

const OWNER: &str = "operrr8wsbpr3ue9d4qj41ge1kcc6r7fdiy6o3ugjrrhi4y77rdo";
const PROFILE_ID: &str = "printful";

fn sample_zones() -> Vec<PubkyMarketShippingZone> {
    vec![
        PubkyMarketShippingZone {
            zone_id: "us".to_string(),
            name: "United States".to_string(),
            countries: vec!["US".to_string()],
            rest_of_world: false,
            rates: vec![
                PubkyMarketShippingRate::PerItem {
                    rate_id: "std".to_string(),
                    label: "Standard".to_string(),
                    first_minor: 479,
                    additional_minor: 240,
                    estimated_min_days: 4,
                    estimated_max_days: 7,
                },
                PubkyMarketShippingRate::Flat {
                    rate_id: "exp".to_string(),
                    label: "Express".to_string(),
                    amount_minor: 1499,
                    estimated_min_days: 2,
                    estimated_max_days: 4,
                },
            ],
        },
        PubkyMarketShippingZone {
            zone_id: "row".to_string(),
            name: "Rest of world".to_string(),
            countries: vec![],
            rest_of_world: true,
            rates: vec![PubkyMarketShippingRate::Free {
                rate_id: "free".to_string(),
                label: "Free".to_string(),
                estimated_min_days: 10,
                estimated_max_days: 20,
            }],
        },
    ]
}

fn literal_profile(source: Option<PubkyMarketShippingProfileSource>) -> PubkyMarketShippingProfile {
    PubkyMarketShippingProfile {
        schema_version: 1,
        record_type: "shipping_profile".to_string(),
        owner_pubky: OWNER.to_string(),
        revision: 1,
        created_at: "2026-11-05T10:00:00Z".to_string(),
        updated_at: "2026-11-05T10:00:00Z".to_string(),
        profile_id: PROFILE_ID.to_string(),
        name: "Printful worldwide".to_string(),
        currency: "USD".to_string(),
        exponent: 2,
        origins: vec!["US".to_string()],
        excluded_countries: vec!["RU".to_string()],
        zones: sample_zones(),
        source,
    }
}

#[test]
fn external_struct_literal_with_source_none_round_trips_without_source_field() {
    let profile = literal_profile(None);
    profile
        .validate(Some(PROFILE_ID))
        .expect("profile literal with source: None is valid");

    let blob = serde_json::to_vec(&profile).expect("profile serializes");
    let json_value: Value = serde_json::from_slice(&blob).expect("serialized JSON parses");
    assert!(
        json_value.get("source").is_none(),
        "source: None must be omitted from JSON: {json_value}"
    );

    let uri = shipping_profile_uri_builder(OWNER.to_string(), PROFILE_ID.to_string());
    let parsed = match PubkyMarketObject::from_uri(&uri, &blob).expect("from_uri accepts profile") {
        PubkyMarketObject::ShippingProfile(parsed) => parsed,
        other => panic!("expected ShippingProfile, got {other:?}"),
    };
    assert_eq!(parsed, profile);
    assert!(parsed.source.is_none());
}

#[test]
fn external_struct_literal_with_source_some_round_trips_and_quotes_identically() {
    let source = PubkyMarketShippingProfileSource {
        provider: "shopify".to_string(),
        external_id: "gid://shopify/DeliveryProfile/107069".to_string(),
        synced_at: "2026-11-09T19:00:00Z".to_string(),
    };
    let imported = literal_profile(Some(source.clone()));
    imported
        .validate(Some(PROFILE_ID))
        .expect("profile literal with source: Some(...) is valid");

    let blob = serde_json::to_vec(&imported).expect("imported profile serializes");
    let json_value: Value = serde_json::from_slice(&blob).expect("serialized JSON parses");
    assert_eq!(
        json_value["source"],
        json!({
            "provider": "shopify",
            "externalId": "gid://shopify/DeliveryProfile/107069",
            "syncedAt": "2026-11-09T19:00:00Z",
        })
    );

    let uri = shipping_profile_uri_builder(OWNER.to_string(), PROFILE_ID.to_string());
    let parsed = match PubkyMarketObject::from_uri(&uri, &blob)
        .expect("from_uri accepts imported profile")
    {
        PubkyMarketObject::ShippingProfile(parsed) => parsed,
        other => panic!("expected ShippingProfile, got {other:?}"),
    };
    assert_eq!(parsed, imported);
    assert_eq!(parsed.source, Some(source));

    let without_source = literal_profile(None);
    assert_eq!(
        quote_shipping(&parsed.zones, &parsed.excluded_countries, "US", "std", 3),
        quote_shipping(
            &without_source.zones,
            &without_source.excluded_countries,
            "US",
            "std",
            3
        )
    );
}

#[test]
fn payload_from_0_2_0_omitting_source_deserializes_and_round_trips() {
    let payload_0_2_0 = json!({
        "schemaVersion": 1,
        "recordType": "shipping_profile",
        "ownerPubky": OWNER,
        "revision": 1,
        "createdAt": "2026-11-05T10:00:00Z",
        "updatedAt": "2026-11-05T10:00:00Z",
        "profileId": PROFILE_ID,
        "name": "Printful worldwide",
        "currency": "USD",
        "exponent": 2,
        "origins": ["US"],
        "excludedCountries": ["RU"],
        "zones": [
            {
                "zoneId": "us",
                "name": "United States",
                "countries": ["US"],
                "rates": [
                    {
                        "pricing": "per_item",
                        "rateId": "std",
                        "label": "Standard",
                        "firstMinor": 479,
                        "additionalMinor": 240,
                        "estimatedMinDays": 4,
                        "estimatedMaxDays": 7
                    },
                    {
                        "pricing": "flat",
                        "rateId": "exp",
                        "label": "Express",
                        "amountMinor": 1499,
                        "estimatedMinDays": 2,
                        "estimatedMaxDays": 4
                    }
                ]
            },
            {
                "zoneId": "row",
                "name": "Rest of world",
                "countries": [],
                "restOfWorld": true,
                "rates": [
                    {
                        "pricing": "free",
                        "rateId": "free",
                        "label": "Free",
                        "estimatedMinDays": 10,
                        "estimatedMaxDays": 20
                    }
                ]
            }
        ]
    });

    let bytes = serde_json::to_vec(&payload_0_2_0).expect("0.2.0 payload serializes");
    let direct: PubkyMarketShippingProfile =
        serde_json::from_slice(&bytes).expect("0.2.0 payload deserializes directly");
    assert!(direct.source.is_none());
    assert_eq!(direct, literal_profile(None));

    let uri = shipping_profile_uri_builder(OWNER.to_string(), PROFILE_ID.to_string());
    let via_uri = match PubkyMarketObject::from_uri(&uri, &bytes)
        .expect("0.2.0 payload validates via from_uri")
    {
        PubkyMarketObject::ShippingProfile(parsed) => parsed,
        other => panic!("expected ShippingProfile, got {other:?}"),
    };
    assert_eq!(via_uri, literal_profile(None));

    let reserialized: Value = serde_json::to_value(&via_uri).expect("reserializes to Value");
    assert!(reserialized.get("source").is_none());
    assert_eq!(reserialized, payload_0_2_0);
}
