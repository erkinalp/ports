//! `quantities/typedata.js` against the JS module run under node: the constants, cleanTypeData (valid and error
//! cases, the deduped error codes), rateQuantity for every basis, money, rateAmount, and the text helpers.

use cc_takeoff::jv::{num_str, stringify};
use cc_takeoff::typedata::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_type_data() {
    assert_eq!(RATE_BASES.to_vec(), ["m2", "ft2", "m", "ft", "each"]);
    assert_eq!(MASONRY_BASES.to_vec(), ["unit", "k", "m3"]);
    assert_eq!(ALL_BASES.to_vec(), ["m2", "ft2", "m", "ft", "each", "unit", "k", "m3"]);
    assert_eq!(
        stringify(&basis_label_json()),
        stringify(&want(r##"{"m2":"m²","ft2":"ft²","m":"m","ft":"ft","each":"each","unit":"unit","k":"1000 units","m3":"m³ mortar"}"##))
    );
    assert_eq!(LIMITS_SIZE, 5000.0);
    assert_eq!(LIMITS_JOINT, 100.0);
    assert_eq!(LIMITS_AMOUNT, 1e9);
    assert_eq!(LIMITS_WASTE, 100.0);
    assert_eq!(LIMITS_EXTRA, 300.0);
    assert_eq!(LIMITS_NAME, 100);
    assert_eq!(stringify(&clean_type_data(&want(r##"null"##))), stringify(&want(r##"{"data":null,"errors":[]}"##)));
    assert_eq!(stringify(&clean_type_data(&want(r##"[]"##))), stringify(&want(r##"{"data":null,"errors":["format"]}"##)));
    assert_eq!(stringify(&clean_type_data(&want(r##"{}"##))), stringify(&want(r##"{"data":null,"errors":[]}"##)));
    assert_eq!(
        stringify(&clean_type_data(&want(
            r##"{"unit":{"name":"Brick","length":215,"height":65,"width":102.5,"waste":0},"mortar":{"name":"Mortar 1:4","joint":10,"extra":5},"rate":{"amount":0.45,"currency":"eur","basis":"unit"}}"##
        ))),
        stringify(&want(
            r##"{"data":{"unit":{"name":"Brick","length":215,"height":65,"width":102.5,"waste":0},"mortar":{"name":"Mortar 1:4","joint":10,"extra":5},"rate":{"amount":0.45,"currency":"EUR","basis":"unit"}},"errors":[]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"unit":{"length":215}}"##))),
        stringify(&want(r##"{"data":null,"errors":["unit_name"]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"unit":{"name":"B","length":0,"height":6000,"width":100}}"##))),
        stringify(&want(r##"{"data":null,"errors":["unit_size"]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"unit":{"name":"B","waste":-1}}"##))),
        stringify(&want(r##"{"data":null,"errors":["unit_waste"]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"unit":{"name":"B","waste":0}}"##))),
        stringify(&want(r##"{"data":{"unit":{"name":"B","waste":0}},"errors":[]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"mortar":{"name":"M"}}"##))),
        stringify(&want(r##"{"data":{"mortar":{"name":"M"}},"errors":[]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"mortar":{"name":"M","joint":0,"extra":0}}"##))),
        stringify(&want(r##"{"data":{"mortar":{"name":"M"}},"errors":[]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"mortar":{"name":"M","joint":-1,"extra":400}}"##))),
        stringify(&want(r##"{"data":null,"errors":["mortar_joint","mortar_extra"]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"rate":{"amount":-1,"currency":"eu","basis":"x"}}"##))),
        stringify(&want(r##"{"data":null,"errors":["rate_amount","rate_currency","rate_basis"]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"rate":{"amount":0,"currency":"usd","basis":"m2"}}"##))),
        stringify(&want(r##"{"data":{"rate":{"amount":0,"currency":"USD","basis":"m2"}},"errors":[]}"##))
    );
    assert_eq!(stringify(&clean_type_data(&want(r##"{"unit":"x"}"##))), stringify(&want(r##"{"data":null,"errors":["unit"]}"##)));
    assert_eq!(stringify(&clean_type_data(&want(r##"{"mortar":5}"##))), stringify(&want(r##"{"data":null,"errors":["mortar"]}"##)));
    assert_eq!(stringify(&clean_type_data(&want(r##"{"rate":3}"##))), stringify(&want(r##"{"data":null,"errors":["rate"]}"##)));
    assert_eq!(stringify(&clean_type_data(&want(r##"{"rate":{}}"##))), stringify(&want(r##"{"data":null,"errors":[]}"##)));
    assert_eq!(
        stringify(&clean_type_data(&want(
            r##"{"unit":{"name":"B","length":-1,"height":-2},"mortar":{"name":"M","joint":-3,"extra":-4}}"##
        ))),
        stringify(&want(r##"{"data":null,"errors":["unit_size","mortar_joint","mortar_extra"]}"##))
    );
    assert_eq!(
        stringify(&clean_type_data(&want(r##"{"unit":{"waste":5}}"##))),
        stringify(&want(r##"{"data":null,"errors":["unit_name"]}"##))
    );
    assert_eq!(rate_quantity("unit", 0.0, 0.0, 0.0, 1832.0, 0.0), 1832.0);
    assert_eq!(rate_quantity("k", 0.0, 0.0, 0.0, 1832.0, 0.0), 1.832);
    assert_eq!(rate_quantity("m3", 0.0, 0.0, 0.0, 0.0, 2500000000.0), 2.5);
    assert_eq!(rate_quantity("m2", 2000000.0, 0.0, 0.0, 0.0, 0.0), 2.0);
    assert_eq!(rate_quantity("ft2", 92903.04, 0.0, 0.0, 0.0, 0.0), 0.9999999999999999);
    assert_eq!(rate_quantity("m", 0.0, 2500.0, 0.0, 0.0, 0.0), 2.5);
    assert_eq!(rate_quantity("ft", 0.0, 914.4000000000001, 0.0, 0.0, 0.0), 3.0);
    assert_eq!(rate_quantity("each", 0.0, 0.0, 7.0, 0.0, 0.0), 7.0);
    assert_eq!(rate_quantity("zz", 0.0, 0.0, 0.0, 0.0, 0.0), 0.0);
    assert_eq!(money(1.005), 1.01);
    assert_eq!(money(-1.005), -1.01);
    assert_eq!(money(2.5), 2.5);
    assert_eq!(money(0.4), 0.4);
    assert_eq!(money(-0.004), 0.0);
    assert_eq!(money(1.23456), 1.23);
    assert_eq!(money(0.0), 0.0);
    assert_eq!(
        stringify(&rate_amount(&want(r##"{"amount":12.5,"basis":"m2"}"##), 2000000.0, 0.0, 0.0, 0.0, 0.0)),
        stringify(&want(r##"25"##))
    );
    assert!(rate_amount(&want("null"), 0.0, 0.0, 0.0, 0.0, 0.0).is_null());
    assert!(rate_amount(&want(r##"{"amount":1.0,"basis":"zz"}"##), 0.0, 0.0, 0.0, 0.0, 0.0).is_null());
    let data = want(r##"{"unit":{"name":"Brick","length":215,"height":65,"width":102.5},"mortar":{"name":"Mortar","joint":10}}"##);
    assert_eq!(unit_text_default(&data), "Brick, 215 mm x 65 mm x 102.5 mm");
    assert_eq!(unit_text(&data, &|mm: f64| format!("[{}]", num_str(mm))), "Brick, [215] x [65] x [102.5]");
    assert_eq!(unit_text_default(&want("{}")), "");
    assert_eq!(unit_text_default(&want(r##"{"unit":{"name":"B"}}"##)), "B");
    assert_eq!(mortar_text_default(&data), "Mortar, 10 mm");
    assert_eq!(mortar_text_default(&want(r##"{"mortar":{"name":"M","joint":0}}"##)), "M");
    assert_eq!(mortar_text_default(&want("{}")), "");
    assert_eq!(rate_text(&want(r##"{"amount":12.5,"currency":"EUR","basis":"m2"}"##)), "12.50 EUR / m²");
    assert_eq!(rate_text(&want("null")), "");
    assert_eq!(amount_text(Some(3.5), "USD"), "3.50 USD");
    assert_eq!(amount_text(None, "USD"), "");
}
