//! Country calling codes (ITU) for labelling numbers from abroad.
//!
//! Pure lookup, no data files. Only international numbers get a country; a
//! short code, a sender id or a national number never does.

use crate::PhoneNumber;

/// A country (or shared zone) behind a calling code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Country {
    pub cc: &'static str,
    pub name: &'static str,
}

/// Calling code to English short name, sorted by code as text.
pub const COUNTRIES: &[(&str, &str)] = &[
    ("1", "US / Canada"),
    ("20", "Egypt"),
    ("211", "South Sudan"),
    ("212", "Morocco"),
    ("213", "Algeria"),
    ("216", "Tunisia"),
    ("218", "Libya"),
    ("220", "Gambia"),
    ("221", "Senegal"),
    ("222", "Mauritania"),
    ("223", "Mali"),
    ("224", "Guinea"),
    ("225", "Ivory Coast"),
    ("226", "Burkina Faso"),
    ("227", "Niger"),
    ("228", "Togo"),
    ("229", "Benin"),
    ("230", "Mauritius"),
    ("231", "Liberia"),
    ("232", "Sierra Leone"),
    ("233", "Ghana"),
    ("234", "Nigeria"),
    ("235", "Chad"),
    ("236", "Central African Republic"),
    ("237", "Cameroon"),
    ("238", "Cape Verde"),
    ("239", "Sao Tome and Principe"),
    ("240", "Equatorial Guinea"),
    ("241", "Gabon"),
    ("242", "Congo"),
    ("243", "DR Congo"),
    ("244", "Angola"),
    ("245", "Guinea-Bissau"),
    ("248", "Seychelles"),
    ("249", "Sudan"),
    ("250", "Rwanda"),
    ("251", "Ethiopia"),
    ("252", "Somalia"),
    ("253", "Djibouti"),
    ("254", "Kenya"),
    ("255", "Tanzania"),
    ("256", "Uganda"),
    ("257", "Burundi"),
    ("258", "Mozambique"),
    ("260", "Zambia"),
    ("261", "Madagascar"),
    ("262", "Reunion"),
    ("263", "Zimbabwe"),
    ("264", "Namibia"),
    ("265", "Malawi"),
    ("266", "Lesotho"),
    ("267", "Botswana"),
    ("268", "Eswatini"),
    ("269", "Comoros"),
    ("27", "South Africa"),
    ("30", "Greece"),
    ("31", "Netherlands"),
    ("32", "Belgium"),
    ("33", "France"),
    ("34", "Spain"),
    ("350", "Gibraltar"),
    ("351", "Portugal"),
    ("352", "Luxembourg"),
    ("353", "Ireland"),
    ("354", "Iceland"),
    ("355", "Albania"),
    ("356", "Malta"),
    ("357", "Cyprus"),
    ("358", "Finland"),
    ("359", "Bulgaria"),
    ("36", "Hungary"),
    ("370", "Lithuania"),
    ("371", "Latvia"),
    ("372", "Estonia"),
    ("373", "Moldova"),
    ("374", "Armenia"),
    ("375", "Belarus"),
    ("376", "Andorra"),
    ("377", "Monaco"),
    ("378", "San Marino"),
    ("380", "Ukraine"),
    ("381", "Serbia"),
    ("382", "Montenegro"),
    ("383", "Kosovo"),
    ("385", "Croatia"),
    ("386", "Slovenia"),
    ("387", "Bosnia and Herzegovina"),
    ("389", "North Macedonia"),
    ("39", "Italy"),
    ("40", "Romania"),
    ("41", "Switzerland"),
    ("420", "Czechia"),
    ("421", "Slovakia"),
    ("423", "Liechtenstein"),
    ("43", "Austria"),
    ("44", "United Kingdom"),
    ("45", "Denmark"),
    ("46", "Sweden"),
    ("47", "Norway"),
    ("48", "Poland"),
    ("49", "Germany"),
    ("502", "Guatemala"),
    ("503", "El Salvador"),
    ("504", "Honduras"),
    ("505", "Nicaragua"),
    ("506", "Costa Rica"),
    ("507", "Panama"),
    ("509", "Haiti"),
    ("51", "Peru"),
    ("52", "Mexico"),
    ("53", "Cuba"),
    ("54", "Argentina"),
    ("55", "Brazil"),
    ("56", "Chile"),
    ("57", "Colombia"),
    ("58", "Venezuela"),
    ("591", "Bolivia"),
    ("592", "Guyana"),
    ("593", "Ecuador"),
    ("595", "Paraguay"),
    ("597", "Suriname"),
    ("598", "Uruguay"),
    ("60", "Malaysia"),
    ("61", "Australia"),
    ("62", "Indonesia"),
    ("63", "Philippines"),
    ("64", "New Zealand"),
    ("65", "Singapore"),
    ("66", "Thailand"),
    ("670", "Timor-Leste"),
    ("673", "Brunei"),
    ("675", "Papua New Guinea"),
    ("676", "Tonga"),
    ("677", "Solomon Islands"),
    ("678", "Vanuatu"),
    ("679", "Fiji"),
    ("685", "Samoa"),
    ("7", "Russia / Kazakhstan"),
    ("81", "Japan"),
    ("82", "South Korea"),
    ("84", "Vietnam"),
    ("852", "Hong Kong"),
    ("853", "Macau"),
    ("855", "Cambodia"),
    ("856", "Laos"),
    ("86", "China"),
    ("880", "Bangladesh"),
    ("886", "Taiwan"),
    ("90", "Turkey"),
    ("91", "India"),
    ("92", "Pakistan"),
    ("93", "Afghanistan"),
    ("94", "Sri Lanka"),
    ("95", "Myanmar"),
    ("960", "Maldives"),
    ("961", "Lebanon"),
    ("962", "Jordan"),
    ("963", "Syria"),
    ("964", "Iraq"),
    ("965", "Kuwait"),
    ("966", "Saudi Arabia"),
    ("967", "Yemen"),
    ("968", "Oman"),
    ("970", "Palestine"),
    ("971", "United Arab Emirates"),
    ("972", "Israel"),
    ("973", "Bahrain"),
    ("974", "Qatar"),
    ("975", "Bhutan"),
    ("976", "Mongolia"),
    ("977", "Nepal"),
    ("98", "Iran"),
    ("992", "Tajikistan"),
    ("993", "Turkmenistan"),
    ("994", "Azerbaijan"),
    ("995", "Georgia"),
    ("996", "Kyrgyzstan"),
    ("998", "Uzbekistan"),
];

/// ISO 3166 alpha-2 code per calling code, in the order of [`COUNTRIES`] (a shared code names its main
/// country: "1" is `US`, "7" is `RU`). The phone words the country in its own language from this.
const ISO: &[&str] = &[
    "US", // 1
    "EG", // 20
    "SS", // 211
    "MA", // 212
    "DZ", // 213
    "TN", // 216
    "LY", // 218
    "GM", // 220
    "SN", // 221
    "MR", // 222
    "ML", // 223
    "GN", // 224
    "CI", // 225
    "BF", // 226
    "NE", // 227
    "TG", // 228
    "BJ", // 229
    "MU", // 230
    "LR", // 231
    "SL", // 232
    "GH", // 233
    "NG", // 234
    "TD", // 235
    "CF", // 236
    "CM", // 237
    "CV", // 238
    "ST", // 239
    "GQ", // 240
    "GA", // 241
    "CG", // 242
    "CD", // 243
    "AO", // 244
    "GW", // 245
    "SC", // 248
    "SD", // 249
    "RW", // 250
    "ET", // 251
    "SO", // 252
    "DJ", // 253
    "KE", // 254
    "TZ", // 255
    "UG", // 256
    "BI", // 257
    "MZ", // 258
    "ZM", // 260
    "MG", // 261
    "RE", // 262
    "ZW", // 263
    "NA", // 264
    "MW", // 265
    "LS", // 266
    "BW", // 267
    "SZ", // 268
    "KM", // 269
    "ZA", // 27
    "GR", // 30
    "NL", // 31
    "BE", // 32
    "FR", // 33
    "ES", // 34
    "GI", // 350
    "PT", // 351
    "LU", // 352
    "IE", // 353
    "IS", // 354
    "AL", // 355
    "MT", // 356
    "CY", // 357
    "FI", // 358
    "BG", // 359
    "HU", // 36
    "LT", // 370
    "LV", // 371
    "EE", // 372
    "MD", // 373
    "AM", // 374
    "BY", // 375
    "AD", // 376
    "MC", // 377
    "SM", // 378
    "UA", // 380
    "RS", // 381
    "ME", // 382
    "XK", // 383
    "HR", // 385
    "SI", // 386
    "BA", // 387
    "MK", // 389
    "IT", // 39
    "RO", // 40
    "CH", // 41
    "CZ", // 420
    "SK", // 421
    "LI", // 423
    "AT", // 43
    "GB", // 44
    "DK", // 45
    "SE", // 46
    "NO", // 47
    "PL", // 48
    "DE", // 49
    "GT", // 502
    "SV", // 503
    "HN", // 504
    "NI", // 505
    "CR", // 506
    "PA", // 507
    "HT", // 509
    "PE", // 51
    "MX", // 52
    "CU", // 53
    "AR", // 54
    "BR", // 55
    "CL", // 56
    "CO", // 57
    "VE", // 58
    "BO", // 591
    "GY", // 592
    "EC", // 593
    "PY", // 595
    "SR", // 597
    "UY", // 598
    "MY", // 60
    "AU", // 61
    "ID", // 62
    "PH", // 63
    "NZ", // 64
    "SG", // 65
    "TH", // 66
    "TL", // 670
    "BN", // 673
    "PG", // 675
    "TO", // 676
    "SB", // 677
    "VU", // 678
    "FJ", // 679
    "WS", // 685
    "RU", // 7
    "JP", // 81
    "KR", // 82
    "VN", // 84
    "HK", // 852
    "MO", // 853
    "KH", // 855
    "LA", // 856
    "CN", // 86
    "BD", // 880
    "TW", // 886
    "TR", // 90
    "IN", // 91
    "PK", // 92
    "AF", // 93
    "LK", // 94
    "MM", // 95
    "MV", // 960
    "LB", // 961
    "JO", // 962
    "SY", // 963
    "IQ", // 964
    "KW", // 965
    "SA", // 966
    "YE", // 967
    "OM", // 968
    "PS", // 970
    "AE", // 971
    "IL", // 972
    "BH", // 973
    "QA", // 974
    "BT", // 975
    "MN", // 976
    "NP", // 977
    "IR", // 98
    "TJ", // 992
    "TM", // 993
    "AZ", // 994
    "GE", // 995
    "KG", // 996
    "UZ", // 998
];

/// Exact lookup of a calling code without the `+`.
pub fn country_of_cc(cc: &str) -> Option<Country> {
    COUNTRIES
        .binary_search_by(|(c, _)| (*c).cmp(cc))
        .ok()
        .map(|i| Country {
            cc: COUNTRIES[i].0,
            name: COUNTRIES[i].1,
        })
}

/// Country of an international number: the longest matching prefix of
/// 3, 2 or 1 digits.
pub fn country_of(raw: &str) -> Option<Country> {
    let number = PhoneNumber::parse(raw).ok()?;
    if !number.is_international() {
        return None;
    }
    let digits = number.as_str().trim_start_matches('+');
    (1..=3)
        .rev()
        .filter_map(|n| digits.get(..n))
        .find_map(country_of_cc)
}

/// Like [`country_of`] but `None` for the home country.
pub fn foreign_country(raw: &str, home_cc: Option<&str>) -> Option<Country> {
    let country = country_of(raw)?;
    let home = home_cc.map(|h| h.trim().trim_start_matches('+'));
    (home != Some(country.cc)).then_some(country)
}

/// The ISO 3166 alpha-2 code of the country behind a calling code (`"90"` is `"TR"`).
pub fn iso_of_cc(cc: &str) -> Option<&'static str> {
    COUNTRIES
        .binary_search_by(|(c, _)| (*c).cmp(cc))
        .ok()
        .and_then(|i| ISO.get(i).copied())
}

/// Caption for a number from abroad, for example `Germany`.
pub fn country_line(raw: &str, home_cc: Option<&str>) -> Option<String> {
    foreign_country(raw, home_cc).map(|c| c.name.to_owned())
}

/// The ISO code of a number from abroad (`"DE"`), so the phone can name the country in its own language.
pub fn country_iso(raw: &str, home_cc: Option<&str>) -> Option<&'static str> {
    foreign_country(raw, home_cc).and_then(|c| iso_of_cc(c.cc))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cc(raw: &str) -> Option<&'static str> {
        country_of(raw).map(|c| c.cc)
    }

    #[test]
    fn finds_countries() {
        assert_eq!(cc("+49 30 1234567"), Some("49"));
        assert_eq!(cc("+1 212 555 0100"), Some("1"));
        assert_eq!(cc("+971 4 123 4567"), Some("971"));
        assert_eq!(cc("+380 44 123 45 67"), Some("380"));
        assert_eq!(cc("0049 30 1234567"), Some("49"));
        assert_eq!(
            country_of("+90 532 111 22 33").map(|c| c.name),
            Some("Turkey")
        );
        assert_eq!(
            country_of("+7 495 123 45 67").map(|c| c.name),
            Some("Russia / Kazakhstan")
        );
    }

    #[test]
    fn rejects_non_international() {
        assert_eq!(cc("+999 123 456"), None);
        assert_eq!(cc("0532 111 22 33"), None);
        assert_eq!(cc("112"), None);
        assert_eq!(cc("Bank"), None);
        assert_eq!(cc(""), None);
    }

    #[test]
    fn exact_lookup() {
        assert_eq!(country_of_cc("44").map(|c| c.name), Some("United Kingdom"));
        assert_eq!(country_of_cc("999"), None);
        assert_eq!(country_of_cc(""), None);
    }

    #[test]
    fn foreign_hides_home() {
        assert_eq!(foreign_country("+90 532 111 22 33", Some("90")), None);
        assert_eq!(foreign_country("+90 532 111 22 33", Some("+90")), None);
        assert_eq!(
            foreign_country("+49 30 1234567", Some("90")).map(|c| c.cc),
            Some("49")
        );
        assert_eq!(
            foreign_country("+49 30 1234567", None).map(|c| c.cc),
            Some("49")
        );
        assert_eq!(
            country_line("+49 30 1234567", Some("90")).as_deref(),
            Some("Germany")
        );
        assert_eq!(country_line("+49 30 1234567", Some("49")), None);
    }

    #[test]
    fn every_calling_code_has_an_iso_code() {
        assert_eq!(ISO.len(), COUNTRIES.len());
        assert!(
            ISO.iter()
                .all(|i| i.len() == 2 && i.chars().all(|c| c.is_ascii_uppercase()))
        );
        assert_eq!(iso_of_cc("90"), Some("TR"));
        assert_eq!(iso_of_cc("49"), Some("DE"));
        assert_eq!(iso_of_cc("999"), None);
        assert_eq!(country_iso("+49 30 1234567", Some("90")), Some("DE"));
        assert_eq!(country_iso("+49 30 1234567", Some("49")), None);
    }

    #[test]
    fn table_is_sorted_without_duplicates() {
        for pair in COUNTRIES.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{} before {}", pair[0].0, pair[1].0);
        }
        for (code, name) in COUNTRIES {
            assert!(!name.is_empty());
            assert!(code.chars().all(|c| c.is_ascii_digit()));
        }
        for n in ["1", "7", "44", "90", "49", "971", "380"] {
            assert!(country_of_cc(n).is_some(), "{n}");
        }
    }
}
