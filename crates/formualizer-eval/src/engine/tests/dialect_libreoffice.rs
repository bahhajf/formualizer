//! `Dialect::LibreOffice` follows LibreOffice Calc where it differs from Excel;
//! the default stays Excel. Each test evaluates the same sheet both ways.

use crate::engine::{Dialect, Engine, EvalConfig};
use crate::test_workbook::TestWorkbook;
use formualizer_common::{ExcelErrorKind, LiteralValue};
use formualizer_parse::parser::parse;

/// Values in column A (rows 1..), formulas in column C (rows 1..); returns C.
fn eval(dialect: Dialect, values: &[LiteralValue], formulas: &[&str]) -> Vec<LiteralValue> {
    let mut engine = Engine::new(
        TestWorkbook::default(),
        EvalConfig::default().with_dialect(dialect),
    );
    engine.add_sheet("Sheet1").ok();
    for (i, v) in values.iter().enumerate() {
        engine
            .set_cell_value("Sheet1", i as u32 + 1, 1, v.clone())
            .unwrap();
    }
    for (i, f) in formulas.iter().enumerate() {
        engine
            .set_cell_formula("Sheet1", i as u32 + 1, 3, parse(f).unwrap())
            .unwrap();
    }
    engine.evaluate_all().unwrap();
    (1..=formulas.len() as u32)
        .map(|r| {
            engine
                .get_cell_value("Sheet1", r, 3)
                .unwrap_or(LiteralValue::Empty)
        })
        .collect()
}

fn text(s: &str) -> LiteralValue {
    LiteralValue::Text(s.into())
}

fn is_value_error(v: &LiteralValue) -> bool {
    matches!(v, LiteralValue::Error(e) if e.kind == ExcelErrorKind::Value)
}

#[test]
fn month_name_date_text_is_a_number_only_in_excel() {
    let values = [text("28 February 2023"), text("2023-02-28")];
    let formulas = [
        "=A1+0",
        "=YEAR(A1)",
        "=VALUE(A1)",
        "=TEXT(A1,\"yyyy\")",
        "=A2+0",
        "=TEXT(A2,\"yyyy\")",
    ];
    let excel = eval(Dialect::Excel, &values, &formulas);
    assert_eq!(excel[0], LiteralValue::Number(44985.0));
    assert_eq!(excel[1], LiteralValue::Number(2023.0));
    assert_eq!(excel[2], LiteralValue::Number(44985.0));
    assert_eq!(excel[3], text("2023"));

    let calc = eval(Dialect::LibreOffice, &values, &formulas);
    assert!(is_value_error(&calc[0]), "{:?}", calc[0]);
    assert!(is_value_error(&calc[1]), "{:?}", calc[1]);
    assert!(is_value_error(&calc[2]), "{:?}", calc[2]);
    // TEXT gives back text it cannot read as a number.
    assert_eq!(calc[3], text("28 February 2023"));
    // ISO 8601 text is unambiguous to both.
    assert_eq!(calc[4], LiteralValue::Number(44985.0));
    assert_eq!(calc[5], text("2023"));
}

#[test]
fn a_reference_to_an_empty_cell_stays_empty_in_libreoffice() {
    // C1 =A1 with A1 empty; the others read C1. (Joining C1 as text is not
    // covered: LibreOffice gives "0x" there, this dialect "x".)
    let formulas = ["=A1", "=C1=\"\"", "=C1=0"];
    let excel = eval(Dialect::Excel, &[], &formulas);
    assert_eq!(
        excel,
        vec![
            LiteralValue::Number(0.0),
            LiteralValue::Boolean(false),
            LiteralValue::Boolean(true),
        ]
    );
    let calc = eval(Dialect::LibreOffice, &[], &formulas);
    assert_eq!(
        calc,
        vec![
            LiteralValue::Empty,
            LiteralValue::Boolean(true),
            LiteralValue::Boolean(true),
        ]
    );
}

#[test]
fn early_serials_count_from_30_december_1899_in_libreoffice() {
    let formulas = [
        "=TEXT(0,\"d mmmm yyyy\")",
        "=TEXT(60,\"d mmmm yyyy\")",
        "=TEXT(61,\"d mmmm yyyy\")",
    ];
    assert_eq!(
        eval(Dialect::Excel, &[], &formulas),
        vec![
            text("0 January 1900"),
            text("29 February 1900"),
            text("1 March 1900")
        ]
    );
    assert_eq!(
        eval(Dialect::LibreOffice, &[], &formulas),
        vec![
            text("30 December 1899"),
            text("28 February 1900"),
            text("1 March 1900")
        ]
    );
}

#[test]
fn iferror_passes_a_cell_reference_through_in_libreoffice() {
    let values = [text("H"), LiteralValue::Number(2.0)];
    let formulas = ["=SUM(IFERROR(A1,0),IFERROR(A2,0))", "=IFERROR(A1,0)"];
    let excel = eval(Dialect::Excel, &values, &formulas);
    assert!(is_value_error(&excel[0]), "{:?}", excel[0]);
    assert_eq!(excel[1], text("H"));
    let calc = eval(Dialect::LibreOffice, &values, &formulas);
    // The text cell is skipped as SUM skips text in a reference.
    assert_eq!(calc[0], LiteralValue::Number(2.0));
    assert_eq!(calc[1], text("H"));
}
