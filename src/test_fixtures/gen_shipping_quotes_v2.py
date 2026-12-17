#!/usr/bin/env python3
"""Regenerates shipping-quotes-v2.json from the v0.3.0 rules in SPEC.md."""
import json
import pathlib

MAX, MAX_UNITS, MAX_BPS = 9007199254740991, 1000000, 10000
OUT = pathlib.Path(__file__).with_name("shipping-quotes-v2.json")


def rate(kind, rate_id, label, lo, hi, **amounts):
    return {"pricing": kind, "rateId": rate_id, "label": label, "estimatedMinDays": lo, "estimatedMaxDays": hi, **amounts}


MAIN_ZONES = [
    {"zoneId": "us", "name": "United States", "countries": ["US"], "rates": [
        rate("flat_free_over", "std_free", "Standard", 4, 8, amountMinor=799, freeOverMinor=5000),
        rate("per_item_free_over", "per_free", "Per-Item Saver", 3, 6, firstMinor=499, additionalMinor=250, freeOverMinor=7500),
        rate("flat_free_over", "exp_free", "Express", 1, 3, amountMinor=1999, freeOverMinor=15000),
        rate("flat", "flat_only", "Flat Courier", 2, 5, amountMinor=1200),
        rate("per_item", "per_only", "Legacy Per-Item", 4, 8, firstMinor=479, additionalMinor=240)]},
    {"zoneId": "eu", "name": "Europe", "countries": ["DE", "PT", "FR"], "rates": [
        rate("per_item_free_over", "per_free", "EU Standard", 6, 12, firstMinor=899, additionalMinor=450, freeOverMinor=10000),
        rate("flat_free_over", "flat_free", "EU Flat", 5, 10, amountMinor=1500, freeOverMinor=10000)]},
    {"zoneId": "row", "name": "Rest of world", "countries": [], "restOfWorld": True, "rates": [
        rate("free", "free", "Free", 10, 20),
        rate("flat_free_over", "intl_free", "International Tracked", 8, 16, amountMinor=2500, freeOverMinor=20000)]},
]
EDGE_ZONES = [
    {"zoneId": "edge_us", "name": "Edge US", "countries": ["US"], "rates": [
        rate("flat_free_over", "zero_fee_min_thresh", "Zero Fee Threshold", 0, 0, amountMinor=0, freeOverMinor=1),
        rate("flat_free_over", "penny_thresh", "One Minor Threshold", 1, 2, amountMinor=500, freeOverMinor=1),
        rate("flat_free_over", "max_thresh", "Max Safe Threshold", 1, 2, amountMinor=MAX, freeOverMinor=MAX),
        rate("per_item_free_over", "per_overflow", "Overflow Below Threshold", 1, 2, firstMinor=MAX - 5, additionalMinor=3, freeOverMinor=5000),
        rate("per_item_free_over", "per_huge", "Huge Per-Item Threshold", 1, 2, firstMinor=0, additionalMinor=MAX, freeOverMinor=1000),
        rate("per_item", "per_v1_overflow", "Legacy Overflow", 1, 2, firstMinor=MAX - 5, additionalMinor=3)]},
]
SAT_ZONES = [
    {"zoneId": "world", "name": "Worldwide", "countries": [], "restOfWorld": True, "rates": [
        rate("flat_free_over", "btc_std", "Worldwide Sats", 3, 7, amountMinor=10000, freeOverMinor=500000)]},
]


def zone_for(zones, excluded, dest):
    if len(dest) != 2 or not all("A" <= c <= "Z" for c in dest):
        return None, "INVALID_DESTINATION"
    if dest in excluded:
        return None, "SHIPPING_UNAVAILABLE_TO_COUNTRY"
    for z in zones:
        if dest in z["countries"]:
            return z, None
    for z in zones:
        if z.get("restOfWorld"):
            return z, None
    return None, "SHIPPING_UNAVAILABLE_TO_COUNTRY"


def first_item_minor(r):
    if r["pricing"] == "free":
        return 0
    return r["amountMinor"] if r["pricing"] in ("flat", "flat_free_over") else r["firstMinor"]


def price_v2(r, units, subtotal):
    k = r["pricing"]
    if k == "free":
        return 0
    if k == "flat":
        return r["amountMinor"]
    if k == "per_item":
        return r["firstMinor"] + (units - 1) * r["additionalMinor"]
    if k == "flat_free_over":
        return 0 if subtotal >= r["freeOverMinor"] else r["amountMinor"]
    if k == "per_item_free_over":
        return 0 if subtotal >= r["freeOverMinor"] else r["firstMinor"] + (units - 1) * r["additionalMinor"]
    raise ValueError(f"unknown pricing kind: {k}")


def quote(zones, excluded, dest, rate_id, units, subtotal=None):
    zone, err = zone_for(zones, excluded, dest)
    if err:
        return {"error": err}
    chosen = next((r for r in zone["rates"] if r["rateId"] == rate_id), None)
    if chosen is None:
        return {"error": "UNKNOWN_SHIPPING_RATE"}
    if not 1 <= units <= MAX_UNITS:
        return {"error": "INVALID_QUANTITY"}
    if subtotal is None:
        if chosen["pricing"] in ("flat_free_over", "per_item_free_over"):
            return {"error": "SHIPPING_SUBTOTAL_REQUIRED"}
        amount = price_v2(chosen, units, 0)
    else:
        if not 0 <= subtotal <= MAX:
            return {"error": "INVALID_SUBTOTAL"}
        amount = price_v2(chosen, units, subtotal)
    if amount > MAX:
        return {"error": "SHIPPING_OVERFLOW"}
    return {
        "zoneId": zone["zoneId"], "rateId": rate_id, "label": chosen["label"],
        "amountMinor": amount, "estimatedMinDays": chosen["estimatedMinDays"],
        "estimatedMaxDays": chosen["estimatedMaxDays"],
    }


def legacy(zones, currency, exponent):
    hi = max(min(first_item_minor(r) for r in z["rates"]) for z in zones)
    base = {
        "id": "legacy", "label": "Shipping",
        "estimatedMinDays": min(r["estimatedMinDays"] for z in zones for r in z["rates"]),
        "estimatedMaxDays": max(r["estimatedMaxDays"] for z in zones for r in z["rates"]),
    }
    if hi == 0:
        return {"pricing": "free", **base}
    return {"pricing": "flat", **base, "price": {"amountMinor": hi, "currency": currency, "exponent": exponent}}


def btc_discount(post_coupon_minor, bps):
    if not 0 <= post_coupon_minor <= MAX:
        return {"error": "INVALID_SUBTOTAL"}
    if not 0 <= bps <= MAX_BPS:
        return {"error": "INVALID_DISCOUNT_BPS"}
    return {"discountMinor": (post_coupon_minor * bps) // MAX_BPS}


def main():
    sets = {"main": (MAIN_ZONES, ["FR", "RU"]), "edge": (EDGE_ZONES, []), "sats": (SAT_ZONES, [])}
    quotes = []

    def add(name, dest, rid, units, sub):
        quotes.append({"zones": name, "destination": dest, "rateId": rid, "units": units, "groupSubtotalMinor": sub, "expected": quote(*sets[name], dest, rid, units, sub)})

    for s in [0, 4999, 5000, 5001, MAX]: add("main", "US", "std_free", 1, s)
    for s in [0, 14999, 15000, 15001]: add("main", "US", "exp_free", 1, s)
    for u in [1, 2, 5]:
        for s in [0, 7499, 7500, 7501]: add("main", "US", "per_free", u, s)
    for r, u, s in [("flat_only", 1, 0), ("flat_only", 5, 50000), ("per_only", 1, 0), ("per_only", 3, 50000)]: add("main", "US", r, u, s)
    for s in [9999, 10000]:
        add("main", "DE", "per_free", 3, s); add("main", "PT", "flat_free", 1, s)
    for d, r, u, s in [("FR", "per_free", 1, 10000), ("RU", "intl_free", 1, 20000), ("BR", "free", 2, 0), ("BR", "intl_free", 2, 19999), ("BR", "intl_free", 2, 20000)]:
        add("main", d, r, u, s)
    for s in [0, 1]:
        add("edge", "US", "zero_fee_min_thresh", 1, s); add("edge", "US", "penny_thresh", 1, s)
    for s in [MAX - 1, MAX]: add("edge", "US", "max_thresh", 1, s)
    for u in [2, 3, MAX_UNITS]:
        add("edge", "US", "per_overflow", u, 4999); add("edge", "US", "per_overflow", u, 5000)
    for u in [2, 3]:
        add("edge", "US", "per_huge", u, 999); add("edge", "US", "per_huge", u, 1000)
    add("edge", "US", "per_v1_overflow", 3, 10000)
    for d in ["us", "USA", "", "U1"]: add("main", d, "missing", 0, -1)
    for n, d, r, u, s in [("edge", "CA", "missing", 0, -1), ("main", "US", "missing", 0, -1), ("main", "US", "free", 1, 5000)]:
        add(n, d, r, u, s)
    for u in [0, -1, MAX_UNITS + 1]: add("main", "US", "std_free", u, -1)
    for s in [-1, MAX + 1]:
        for d, r in [("US", "std_free"), ("US", "flat_only"), ("BR", "free")]: add("main", d, r, 1, s)

    all_rates = []
    for n, d, u, s in [
        ("main", "US", 2, 4999), ("main", "US", 2, 5000), ("main", "US", 3, 7500),
        ("main", "US", 3, 15000), ("main", "DE", 3, 9999), ("main", "DE", 3, 10000),
        ("main", "BR", 1, 19999), ("main", "BR", 1, 20000), ("main", "FR", 1, 5000),
        ("main", "us", 1, 5000), ("main", "US", 0, 5000), ("main", "US", 1, -1),
        ("main", "US", 1, MAX + 1), ("edge", "CA", 1, 5000), ("edge", "US", 3, 4999),
    ]:
        zones, excl = sets[n]
        zone, err = zone_for(zones, excl, d)
        if err: expected = {"error": err}
        elif not 1 <= u <= MAX_UNITS: expected = {"error": "INVALID_QUANTITY"}
        elif not 0 <= s <= MAX: expected = {"error": "INVALID_SUBTOTAL"}
        else:
            qs = [quote(zones, excl, d, r["rateId"], u, s) for r in zone["rates"]]
            expected = next((q for q in qs if "error" in q), {"quotes": qs})
        all_rates.append({"zones": n, "destination": d, "units": u, "groupSubtotalMinor": s, "expected": expected})

    v1_fail_closed = {
        "quotes": [
            {"zones": n, "destination": d, "rateId": r, "units": u, "expected": quote(*sets[n], d, r, u)}
            for n, d, r, u in [
                ("main", "US", "std_free", 1), ("main", "US", "exp_free", 1), ("main", "US", "per_free", 3),
                ("main", "DE", "per_free", 2), ("main", "BR", "intl_free", 1), ("main", "US", "flat_only", 2),
                ("main", "US", "per_only", 3), ("main", "BR", "free", 1), ("main", "US", "std_free", 0),
                ("main", "FR", "std_free", 1),
            ]
        ],
        "allRates": [{"zones": "main", "destination": d, "units": 2, "expected": {"error": "SHIPPING_SUBTOTAL_REQUIRED"}} for d in ["US", "DE", "BR"]],
    }

    grp = lambda z, d, r, u, pre, promo: {"zones": z, "destination": d, "rateId": r, "units": u, "preCouponSubtotalMinor": pre, "promoDiscountMinor": promo}
    fg8 = []
    for name, groups, bps in [
        ("promo_drops_below_threshold_btc_excludes_shipping", [grp("main", "US", "std_free", 2, 6000, 1500)], 500),
        ("promo_at_exact_threshold_btc_drops_below_keeps_free_shipping", [grp("main", "US", "std_free", 2, 6000, 1000)], 1000),
        ("multi_group_independent_thresholds_btc_never_discounts_shipping", [grp("main", "US", "std_free", 1, 4500, 0), grp("main", "US", "std_free", 1, 5500, 0)], 500),
        ("full_coupon_zero_subtotal_still_pays_shipping", [grp("main", "US", "std_free", 1, 6000, 6000)], 500),
        ("per_item_free_over_below_and_at_threshold_multi_group", [grp("main", "US", "per_free", 3, 8000, 501), grp("main", "DE", "per_free", 2, 10000, 0)], 250),
        ("btc_discount_floor_rounding_never_rounds_up", [grp("main", "US", "std_free", 1, 999, 0)], 500),
        ("btc_discount_single_minor_unit_floors_to_zero", [grp("edge", "US", "penny_thresh", 1, 1, 0)], 9999),
        ("btc_denominated_satoshi_listing_fg8", [grp("sats", "US", "btc_std", 1, 500000, 50000)], 300),
        ("max_safe_integer_i128_precision_exact_floor", [grp("edge", "US", "max_thresh", 1, MAX, 0)], 9999),
    ]:
        gs, total_post = [], 0
        for g in groups:
            post = g["preCouponSubtotalMinor"] - g["promoDiscountMinor"]
            q = quote(*sets[g["zones"]], g["destination"], g["rateId"], g["units"], post)
            assert "error" not in q, q
            gs.append(q["amountMinor"]); total_post += post
        total_ship = sum(gs)
        disc = btc_discount(total_post, bps)["discountMinor"]
        fg8.append({
            "name": name, "groups": groups, "bitcoinDiscountBps": bps,
            "expected": {"postCouponMerchandiseMinor": total_post, "groupShippingMinor": gs, "totalShippingMinor": total_ship, "railDiscountMinor": disc, "settledTotalMinor": (total_post - disc) + total_ship},
        })

    btc_vectors = [
        {"postCouponMerchandiseMinor": a, "bitcoinDiscountBps": b, "expected": btc_discount(a, b)}
        for a, b in [
            (0, 0), (0, 500), (0, MAX_BPS), (1, 9999), (1, MAX_BPS), (999, 500),
            (4500, 500), (5000, 1000), (MAX, 0), (MAX, 1), (MAX, 500), (MAX, 9999),
            (MAX, MAX_BPS), (-1, 500), (MAX + 1, 500), (5000, -1), (5000, MAX_BPS + 1), (-1, -1),
        ]
    ]
    doc = {
        "description": "Shipping quote v2 and FG8=a pricing conformance vectors for flat_free_over, per_item_free_over, quote_shipping_v2, quote_all_shipping_rates_v2, bitcoin_rail_discount_minor, and legacy v1 fail-closed enforcement. Generated by gen_shipping_quotes_v2.py from SPEC.md.",
        "currency": "USD", "exponent": 2,
        "zoneSets": {k: {"zones": z, "excludedCountries": e} for k, (z, e) in sets.items()},
        "quotes": quotes, "allRates": all_rates, "v1FailClosed": v1_fail_closed,
        "legacy": [{"zones": "main", "expected": legacy(MAIN_ZONES, "USD", 2)}, {"zones": "edge", "expected": legacy(EDGE_ZONES, "USD", 2)}],
        "bitcoinRailDiscount": btc_vectors, "fg8Stacking": fg8,
    }
    cl = lambda items, i=4: "[\n" + ",\n".join(" " * i + json.dumps(x) for x in items) + "\n" + " " * (i - 2) + "]"
    zs = "{\n" + ",\n".join(f'    {json.dumps(k)}: {{"zones": {cl(v["zones"], 6)}, "excludedCountries": {json.dumps(v["excludedCountries"])}}}' for k, v in doc["zoneSets"].items()) + "\n  }"
    rendered = "\n".join([
        "{", f'  "description": {json.dumps(doc["description"])},', f'  "currency": {json.dumps(doc["currency"])},', f'  "exponent": {json.dumps(doc["exponent"])},',
        f'  "zoneSets": {zs},', f'  "quotes": {cl(doc["quotes"])},', f'  "allRates": {cl(doc["allRates"])},',
        '  "v1FailClosed": {', f'    "quotes": {cl(doc["v1FailClosed"]["quotes"], 6)},', f'    "allRates": {cl(doc["v1FailClosed"]["allRates"], 6)}', "  },",
        f'  "legacy": {cl(doc["legacy"])},', f'  "bitcoinRailDiscount": {cl(doc["bitcoinRailDiscount"])},', f'  "fg8Stacking": {cl(doc["fg8Stacking"])}', "}",
    ]) + "\n"
    assert json.loads(rendered) == doc
    OUT.write_text(rendered)
    print(f"wrote {OUT.name}: {len(quotes)} quotes, {len(all_rates)} allRates, {len(btc_vectors)} btc, {len(fg8)} fg8")


if __name__ == "__main__":
    main()
