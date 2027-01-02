//! Results checked against Microsoft Excel. Most cases are the worked examples on the
//! function pages of Microsoft's Excel help (support.microsoft.com), with their data.

use super::*;

fn sheet(cells: &[(&str, &str)]) -> SheetCells {
    cells.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn show(f: &str, s: &SheetCells) -> String {
    evaluate(f, s).display_string()
}

fn close(f: &str, s: &SheetCells, want: f64, tol: f64) {
    match evaluate(f, s) {
        CellValue::Number(n) => assert!((n - want).abs() <= tol, "{f}: got {n}, want {want}"),
        other => panic!("{f}: got {other:?}, want {want}"),
    }
}

macro_rules! check {
    ($s:expr; $($f:expr => $want:expr),* $(,)?) => {
        $( assert_eq!(show($f, $s), $want, "formula {}", $f); )*
    };
}

#[test]
fn operators_and_precedence() {
    let s = sheet(&[("A1", "5"), ("A2", "abc"), ("A3", "")]);
    check!(&s;
        "=1+2*3" => "7",
        "=(1+2)*3" => "9",
        "=-2^2" => "4",
        "=2^3^2" => "64",
        "=10/4" => "2.5",
        "=1/0" => "#DIV/0!",
        "=0.1+0.2" => "0.3",
        "=5%" => "0.05",
        "=50%*A1" => "2.5",
        "=\"3\"+4" => "7",
        "=\"a\"+1" => "#VALUE!",
        "=A2*2" => "#VALUE!",
        "=\"ab\"&\"cd\"" => "abcd",
        "=1&2" => "12",
        "=\"Total: \"&A1*2" => "Total: 10",
        "=TRUE+1" => "2",
        "=1=1" => "TRUE",
        "=\"a\"=\"A\"" => "TRUE",
        "=\"b\">\"a\"" => "TRUE",
        "=\"a\">1" => "TRUE",
        "=TRUE>\"z\"" => "TRUE",
        "=0^0" => "#NUM!",
        "=Z99+1" => "1",
        "=Z99" => "0",
        "=1/3" => "0.333333333",
        "=123456789*1000" => "1.23457E+11",
        "=(1+2" => "#NAME?",
        "=FOO(1)" => "#NAME?",
        "=#N/A" => "#N/A",
    );
}

#[test]
fn sums_counts_and_averages() {
    let s = sheet(&[("A1", "1"), ("A2", "'2"), ("A3", "TRUE"), ("A4", "4"), ("B1", "10"), ("B2", "=1/0")]);
    check!(&s;
        "=SUM(A1:A4)" => "5",
        "=SUM(1,\"2\",TRUE)" => "4",
        "=SUM(\"abc\")" => "#VALUE!",
        "=SUM(A1:B1)" => "11",
        "=SUM(B1:B2)" => "#DIV/0!",
        "=SUM(A:A)" => "5",
        "=AVERAGE(1,2,3,4)" => "2.5",
        "=AVERAGE(A1:A4)" => "2.5",
        "=AVERAGEA(A1:A4)" => "1.5",
        "=AVERAGE(Z1:Z5)" => "#DIV/0!",
        "=COUNT(1,\"2\",\"a\",TRUE)" => "3",
        "=COUNT(A1:A4)" => "2",
        "=COUNTA(A1:A4)" => "4",
        "=COUNTA(A1:A5)" => "4",
        "=MAX(A1:A4)" => "4",
        "=MIN(A1:A4)" => "1",
        "=MAX(Z1:Z3)" => "0",
        "=MAXA(A1:A4)" => "4",
        "=PRODUCT(2,3,4)" => "24",
        "=SUMSQ(3,4)" => "25",
        "=SUMPRODUCT({3,4;8,6;1,9},{2,7;6,7;5,3})" => "156",
    );
}

#[test]
fn rounding_like_excel() {
    let s = sheet(&[]);
    check!(&s;
        "=ROUND(2.15,1)" => "2.2",
        "=ROUND(2.149,1)" => "2.1",
        "=ROUND(-1.475,2)" => "-1.48",
        "=ROUND(21.5,-1)" => "20",
        "=ROUND(626.3,-3)" => "1000",
        "=ROUND(1.98,-1)" => "0",
        "=ROUND(-50.55,-2)" => "-100",
        "=ROUND(2.675,2)" => "2.68",
        "=ROUND(2.5,0)" => "3",
        "=ROUND(-2.5,0)" => "-3",
        "=ROUNDUP(3.2,0)" => "4",
        "=ROUNDUP(76.9,0)" => "77",
        "=ROUNDUP(3.14159,3)" => "3.142",
        "=ROUNDUP(-3.14159,1)" => "-3.2",
        "=ROUNDUP(31415.92654,-2)" => "31500",
        "=ROUNDUP(0.1*3,1)" => "0.3",
        "=ROUNDDOWN(3.2,0)" => "3",
        "=ROUNDDOWN(76.9,0)" => "76",
        "=ROUNDDOWN(3.14159,3)" => "3.141",
        "=ROUNDDOWN(-3.14159,1)" => "-3.1",
        "=ROUNDDOWN(31415.92654,-2)" => "31400",
        "=INT(8.9)" => "8",
        "=INT(-8.9)" => "-9",
        "=TRUNC(8.9)" => "8",
        "=TRUNC(-8.9)" => "-8",
        "=TRUNC(0.45)" => "0",
        "=MOD(3,2)" => "1",
        "=MOD(-3,2)" => "1",
        "=MOD(3,-2)" => "-1",
        "=MOD(-3,-2)" => "-1",
        "=MOD(5,0)" => "#DIV/0!",
        "=CEILING(2.5,1)" => "3",
        "=CEILING(-2.5,-2)" => "-4",
        "=CEILING(-2.5,2)" => "-2",
        "=CEILING(1.5,0.1)" => "1.5",
        "=CEILING(0.234,0.01)" => "0.24",
        "=FLOOR(3.7,2)" => "2",
        "=FLOOR(-2.5,-2)" => "-2",
        "=FLOOR(2.5,-2)" => "#NUM!",
        "=FLOOR(1.58,0.1)" => "1.5",
        "=FLOOR(0.234,0.01)" => "0.23",
        "=CEILING.MATH(24.3,5)" => "25",
        "=CEILING.MATH(-8.1,2)" => "-8",
        "=CEILING.MATH(-5.5,2,-1)" => "-6",
        "=FLOOR.MATH(24.3,5)" => "20",
        "=FLOOR.MATH(-8.1,2)" => "-10",
        "=FLOOR.MATH(-5.5,2,-1)" => "-4",
        "=MROUND(10,3)" => "9",
        "=MROUND(-10,-3)" => "-9",
        "=MROUND(1.3,0.2)" => "1.4",
        "=MROUND(5,-2)" => "#NUM!",
        "=EVEN(1.5)" => "2",
        "=EVEN(3)" => "4",
        "=EVEN(2)" => "2",
        "=EVEN(-1)" => "-2",
        "=ODD(1.5)" => "3",
        "=ODD(3)" => "3",
        "=ODD(2)" => "3",
        "=ODD(-1)" => "-1",
        "=ODD(-2)" => "-3",
    );
}

#[test]
fn maths() {
    let s = sheet(&[]);
    check!(&s;
        "=SQRT(16)" => "4",
        "=SQRT(-16)" => "#NUM!",
        "=ABS(-4)" => "4",
        "=POWER(5,2)" => "25",
        "=POWER(98.6,3.2)" => "2401077.222",
        "=POWER(4,5/4)" => "5.656854249",
        "=FACT(5)" => "120",
        "=FACT(1.9)" => "1",
        "=FACT(0)" => "1",
        "=FACT(-1)" => "#NUM!",
        "=COMBIN(8,2)" => "28",
        "=PERMUT(100,3)" => "970200",
        "=GCD(5,2)" => "1",
        "=GCD(24,36)" => "12",
        "=GCD(7,1)" => "1",
        "=LCM(5,2)" => "10",
        "=LCM(24,36)" => "72",
        "=QUOTIENT(5,2)" => "2",
        "=QUOTIENT(4.5,3.1)" => "1",
        "=QUOTIENT(-10,3)" => "-3",
        "=SIGN(10)" => "1",
        "=SIGN(4-4)" => "0",
        "=SIGN(-0.00001)" => "-1",
        "=LOG(10)" => "1",
        "=LOG(8,2)" => "3",
        "=LOG(86,2.7182818)" => "4.454347343",
        "=LN(86)" => "4.454347296",
        "=EXP(1)" => "2.718281828",
        "=LOG10(86)" => "1.934498451",
        "=PI()" => "3.141592654",
        "=DEGREES(PI())" => "180",
        "=RADIANS(270)" => "4.71238898",
        "=SIN(PI()/2)" => "1",
        "=ATAN2(1,1)" => "0.785398163",
    );
    // RAND stays between 0 and 1, RANDBETWEEN between its bounds.
    let r: f64 = show("=RAND()", &s).parse().unwrap();
    assert!((0.0..1.0).contains(&r));
    let rb: f64 = show("=RANDBETWEEN(1,6)", &s).parse().unwrap();
    assert!((1.0..=6.0).contains(&rb) && rb.fract() == 0.0);
}

#[test]
fn statistics() {
    let s = sheet(&[
        ("A1", "1345"), ("A2", "1301"), ("A3", "1368"), ("A4", "1322"), ("A5", "1310"),
        ("A6", "1370"), ("A7", "1318"), ("A8", "1350"), ("A9", "1303"), ("A10", "1299"),
        ("B1", "7"), ("B2", "3.5"), ("B3", "3.5"), ("B4", "1"), ("B5", "2"),
        ("C1", "89"), ("C2", "88"), ("C3", "92"), ("C4", "101"), ("C5", "94"), ("C6", "97"), ("C7", "95"),
    ]);
    check!(&s;
        "=STDEV(A1:A10)" => "27.46391572",
        "=STDEV.S(A1:A10)" => "27.46391572",
        "=STDEV.P(A1:A10)" => "26.05455814",
        "=STDEVP(A1:A10)" => "26.05455814",
        "=VAR(A1:A10)" => "754.2666667",
        "=VAR.P(A1:A10)" => "678.84",
        "=MEDIAN(1,2,3,4,5)" => "3",
        "=MEDIAN(1,2,3,4,5,6)" => "3.5",
        "=MODE(5.6,4,4,3,2,4)" => "4",
        "=MODE(1,2,3)" => "#N/A",
        "=LARGE({3,4,5,2,3,4,5,6,4,7},3)" => "5",
        "=LARGE({3,4,5,2,3,4,5,6,4,7},7)" => "4",
        "=SMALL({3,4,5,2,3,4,6,4,7},4)" => "4",
        "=SMALL({1,4,8,3,7,12,54,8,23},2)" => "3",
        "=RANK(B2,B1:B5,1)" => "3",
        "=RANK(B1,B1:B5)" => "1",
        "=RANK.AVG(94,C1:C7)" => "4",
        "=RANK.EQ(94,C1:C7)" => "4",
        "=PERCENTILE({1,3,2,4},0.3)" => "1.9",
        "=QUARTILE({1,2,4,7,8,9,10,12},1)" => "3.5",
    );
}

#[test]
fn conditions() {
    let s = sheet(&[
        // COUNTIF example
        ("A2", "apples"), ("A3", "oranges"), ("A4", "peaches"), ("A5", "apples"),
        ("B2", "32"), ("B3", "54"), ("B4", "75"), ("B5", "86"),
        // SUMIF example
        ("D2", "100000"), ("D3", "200000"), ("D4", "300000"), ("D5", "400000"),
        ("E2", "7000"), ("E3", "14000"), ("E4", "21000"), ("E5", "28000"), ("F2", "250000"),
        // SUMIFS example
        ("H2", "5"), ("H3", "4"), ("H4", "15"), ("H5", "3"), ("H6", "22"), ("H7", "12"), ("H8", "10"), ("H9", "33"),
        ("I2", "Apples"), ("I3", "Apples"), ("I4", "Artichokes"), ("I5", "Artichokes"), ("I6", "Bananas"), ("I7", "Bananas"), ("I8", "Carrots"), ("I9", "Carrots"),
        ("J2", "Tom"), ("J3", "Sarah"), ("J4", "Tom"), ("J5", "Sarah"), ("J6", "Tom"), ("J7", "Sarah"), ("J8", "Tom"), ("J9", "Sarah"),
        // MAXIFS example
        ("L2", "89"), ("L3", "93"), ("L4", "96"), ("L5", "85"), ("L6", "91"), ("L7", "88"),
        ("M2", "1"), ("M3", "2"), ("M4", "2"), ("M5", "3"), ("M6", "1"), ("M7", "1"),
        ("O1", "x"), ("O2", "=\"\""), ("O4", "y"),
    ]);
    check!(&s;
        "=COUNTIF(A2:A5,\"apples\")" => "2",
        "=COUNTIF(A2:A5,A4)" => "1",
        "=COUNTIF(A2:A5,A2)+COUNTIF(A2:A5,A3)" => "3",
        "=COUNTIF(B2:B5,\">55\")" => "2",
        "=COUNTIF(B2:B5,\"<>\"&B4)" => "3",
        "=COUNTIF(B2:B5,\">=32\")-COUNTIF(B2:B5,\">85\")" => "3",
        "=COUNTIF(A2:A5,\"*\")" => "4",
        "=COUNTIF(A2:A5,\"?????es\")" => "2",
        "=COUNTIF(A2:A5,\"APPLES\")" => "2",
        "=COUNTIF(B2:B5,75)" => "1",
        "=COUNTIF(O1:O4,\"\")" => "2",
        "=COUNTIF(O1:O4,\"<>\")" => "3",
        "=COUNTBLANK(O1:O4)" => "2",
        "=SUMIF(D2:D5,\">160000\",E2:E5)" => "63000",
        "=SUMIF(D2:D5,\">160000\")" => "900000",
        "=SUMIF(D2:D5,300000,E2:E5)" => "21000",
        "=SUMIF(D2:D5,\">\"&F2,E2:E5)" => "49000",
        "=SUMIF(D2:D5,\">160000\",E2)" => "63000",
        "=SUMIFS(H2:H9,I2:I9,\"=A*\",J2:J9,\"Tom\")" => "20",
        "=SUMIFS(H2:H9,I2:I9,\"<>Bananas\",J2:J9,\"Tom\")" => "30",
        "=COUNTIFS(I2:I9,\"A*\",J2:J9,\"Sarah\")" => "2",
        "=AVERAGEIF(E2:E5,\"<23000\")" => "14000",
        "=AVERAGEIF(D2:D5,\"<250000\")" => "150000",
        "=AVERAGEIF(D2:D5,\"<95000\")" => "#DIV/0!",
        "=AVERAGEIF(D2:D5,\">250000\",E2:E5)" => "24500",
        "=AVERAGEIFS(H2:H9,J2:J9,\"Tom\")" => "13",
        "=MAXIFS(L2:L7,M2:M7,1)" => "91",
        "=MINIFS(L2:L7,M2:M7,1)" => "88",
        "=SUMIFS(H2:H9,I2:I9,\"Apples\",J2:J3,\"Tom\")" => "#VALUE!",
    );
}

#[test]
fn logic_and_information() {
    let s = sheet(&[("A1", "=\"\""), ("A3", "5"), ("A4", "=1/0")]);
    check!(&s;
        "=IF(1>2,\"a\")" => "FALSE",
        "=IF(1<2,\"a\",\"b\")" => "a",
        "=IF(TRUE,1/0,1)" => "#DIV/0!",
        "=IF(FALSE,1/0,1)" => "1",
        "=IF(A4>1,1,2)" => "#DIV/0!",
        "=IFERROR(1/0,\"x\")" => "x",
        "=IFERROR(A4,0)" => "0",
        "=IFERROR(5,0)" => "5",
        "=IFNA(NA(),\"x\")" => "x",
        "=IFNA(1/0,\"x\")" => "#DIV/0!",
        "=AND(TRUE,TRUE)" => "TRUE",
        "=AND(TRUE,FALSE)" => "FALSE",
        "=AND(2+2=4,2+3=5)" => "TRUE",
        "=OR(1+1=1,2+2=5)" => "FALSE",
        "=OR(TRUE,FALSE)" => "TRUE",
        "=XOR(3>0,2<9)" => "FALSE",
        "=XOR(3>12,4>6)" => "FALSE",
        "=XOR(TRUE,FALSE)" => "TRUE",
        "=NOT(FALSE)" => "TRUE",
        "=NOT(1+1=2)" => "FALSE",
        "=IFS(93>89,\"A\",93>79,\"B\")" => "A",
        "=IFS(1>2,\"A\")" => "#N/A",
        "=SWITCH(2,1,\"one\",2,\"two\",\"?\")" => "two",
        "=SWITCH(9,1,\"one\",\"?\")" => "?",
        "=SWITCH(99,1,\"one\")" => "#N/A",
        "=ISBLANK(A2)" => "TRUE",
        "=ISBLANK(A1)" => "FALSE",
        "=ISNUMBER(\"1\")" => "FALSE",
        "=ISNUMBER(A3)" => "TRUE",
        "=ISTEXT(\"1\")" => "TRUE",
        "=ISERR(NA())" => "FALSE",
        "=ISERROR(NA())" => "TRUE",
        "=ISNA(NA())" => "TRUE",
        "=ISLOGICAL(TRUE)" => "TRUE",
        "=ISEVEN(-1)" => "FALSE",
        "=ISEVEN(2.5)" => "TRUE",
        "=ISODD(5)" => "TRUE",
        "=N(\"7\")" => "0",
        "=N(TRUE)" => "1",
        "=T(1)" => "",
        "=T(\"x\")" => "x",
        "=TYPE(\"a\")" => "2",
        "=TYPE(1)" => "1",
        "=ERROR.TYPE(1/0)" => "2",
        "=ERROR.TYPE(NA())" => "7",
        "=ERROR.TYPE(1)" => "#N/A",
    );
}

#[test]
fn text_functions() {
    let s = sheet(&[]);
    check!(&s;
        "=LEN(\"Phoenix, AZ\")" => "11",
        "=LEN(\"\")" => "0",
        "=LEN(\"     One   \")" => "11",
        "=LEN(\"สวัสดี\")" => "6",
        "=LEFT(\"Sale Price\",4)" => "Sale",
        "=LEFT(\"Sweden\")" => "S",
        "=RIGHT(\"Sale Price\",5)" => "Price",
        "=RIGHT(\"Stock Number\")" => "r",
        "=MID(\"Fluid Flow\",1,5)" => "Fluid",
        "=MID(\"Fluid Flow\",7,20)" => "Flow",
        "=MID(\"Fluid Flow\",20,5)" => "",
        "=LEFT(\"ภาษาไทย\",4)" => "ภาษา",
        "=UPPER(\"total\")" => "TOTAL",
        "=LOWER(\"E. E. Cummings\")" => "e. e. cummings",
        "=PROPER(\"this is a TITLE\")" => "This Is A Title",
        "=PROPER(\"2-way street\")" => "2-Way Street",
        "=PROPER(\"76BudGet\")" => "76Budget",
        "=TRIM(\" First Quarter     Earnings \")" => "First Quarter Earnings",
        "=SUBSTITUTE(\"Sales Data\",\"Sales\",\"Cost\")" => "Cost Data",
        "=SUBSTITUTE(\"Quarter 1, 2008\",\"1\",\"2\",1)" => "Quarter 2, 2008",
        "=SUBSTITUTE(\"Quarter 1, 2011\",\"1\",\"2\",3)" => "Quarter 1, 2012",
        "=REPLACE(\"abcdefghijk\",6,5,\"*\")" => "abcde*k",
        "=REPLACE(\"2009\",3,2,\"10\")" => "2010",
        "=REPLACE(\"123456\",1,3,\"@\")" => "@456",
        "=FIND(\"M\",\"Miriam McGovern\")" => "1",
        "=FIND(\"m\",\"Miriam McGovern\")" => "6",
        "=FIND(\"M\",\"Miriam McGovern\",3)" => "8",
        "=FIND(\"z\",\"abc\")" => "#VALUE!",
        "=SEARCH(\"e\",\"Statements\",6)" => "7",
        "=SEARCH(\"margin\",\"Profit Margin\")" => "8",
        "=SEARCH(\"p?o\",\"Apropos\")" => "2",
        "=CONCATENATE(\"Stream population for \",\"species\",\" is \",32,\"/mile\")" => "Stream population for species is 32/mile",
        "=CONCAT(\"a\",1,TRUE)" => "a1TRUE",
        "=TEXTJOIN(\", \",TRUE,\"a\",\"\",\"b\")" => "a, b",
        "=TEXTJOIN(\"-\",FALSE,\"a\",\"\",\"b\")" => "a--b",
        "=REPT(\"-\",3)" => "---",
        "=EXACT(\"word\",\"Word\")" => "FALSE",
        "=EXACT(\"word\",\"word\")" => "TRUE",
        "=VALUE(\"$1,000\")" => "1000",
        "=VALUE(\"16:48:00\")-VALUE(\"12:00:00\")" => "0.2",
        "=VALUE(\"abc\")" => "#VALUE!",
        "=NUMBERVALUE(\"2.500,27\",\",\",\".\")" => "2500.27",
        "=TEXT(1234.567,\"$#,##0.00\")" => "$1,234.57",
        "=TEXT(0.285,\"0.0%\")" => "28.5%",
        "=TEXT(45322,\"dd/mm/yyyy\")" => "31/01/2024",
        "=TEXT(45322,\"d/m/bbbb\")" => "31/1/2567",
        "=FIXED(1234.567,1)" => "1,234.6",
        "=FIXED(1234.567,-1)" => "1,230",
        "=FIXED(-1234.567,-1,TRUE)" => "-1230",
        "=FIXED(44.332)" => "44.33",
        "=CHAR(65)" => "A",
        "=CODE(\"A\")" => "65",
        "=UNICODE(\"ก\")" => "3585",
        "=UNICHAR(3585)" => "ก",
        "=CLEAN(CHAR(9)&\"Monthly report\"&CHAR(10))" => "Monthly report",
        "=BAHTTEXT(1234)" => "หนึ่งพันสองร้อยสามสิบสี่บาทถ้วน",
        "=BAHTTEXT(21.25)" => "ยี่สิบเอ็ดบาทยี่สิบห้าสตางค์",
        "=BAHTTEXT(11)" => "สิบเอ็ดบาทถ้วน",
        "=BAHTTEXT(101)" => "หนึ่งร้อยเอ็ดบาทถ้วน",
        "=BAHTTEXT(1)" => "หนึ่งบาทถ้วน",
        "=BAHTTEXT(1000000)" => "หนึ่งล้านบาทถ้วน",
        "=BAHTTEXT(0.5)" => "ห้าสิบสตางค์",
    );
}

#[test]
fn dates_and_times() {
    let s = sheet(&[("A1", "31/1/2567"), ("A2", "2024-02-29")]);
    check!(&s;
        "=DATE(2024,1,31)" => "45322",
        "=DATE(2024,14,1)" => "45689",
        "=DATE(2008,1,-15)" => "39432",
        "=YEAR(45322)" => "2024",
        "=MONTH(45322)" => "1",
        "=DAY(45322)" => "31",
        "=A1+1" => "45323",
        "=YEAR(A1)" => "2024",
        "=A2-A1" => "29",
        "=WEEKDAY(DATE(2008,2,14))" => "5",
        "=WEEKDAY(DATE(2008,2,14),2)" => "4",
        "=WEEKDAY(DATE(2008,2,14),3)" => "3",
        "=WEEKDAY(DATE(2008,2,14),11)" => "4",
        "=WEEKDAY(DATE(2008,2,14),16)" => "6",
        "=EDATE(DATE(2011,1,15),1)" => "40589",
        "=EDATE(DATE(2011,1,15),-1)" => "40527",
        "=EDATE(DATE(2011,1,31),1)" => "40602",
        "=EOMONTH(DATE(2011,1,1),1)" => "40602",
        "=EOMONTH(DATE(2011,1,1),-3)" => "40482",
        "=DATEDIF(DATE(2001,1,1),DATE(2003,1,1),\"Y\")" => "2",
        "=DATEDIF(DATE(2001,6,1),DATE(2002,8,15),\"D\")" => "440",
        "=DATEDIF(DATE(2001,6,1),DATE(2002,8,15),\"YD\")" => "75",
        "=DATEDIF(DATE(2001,6,1),DATE(2002,8,15),\"MD\")" => "14",
        "=DATEDIF(DATE(2001,6,1),DATE(2002,8,15),\"YM\")" => "2",
        "=DATEDIF(DATE(2001,6,1),DATE(2002,8,15),\"M\")" => "14",
        "=DAYS(DATE(2021,3,15),DATE(2021,2,1))" => "42",
        "=NETWORKDAYS(DATE(2012,10,1),DATE(2013,3,1))" => "110",
        "=NETWORKDAYS(DATE(2012,10,1),DATE(2013,3,1),DATE(2012,11,22))" => "109",
        "=WORKDAY(DATE(2008,10,1),151)" => "39933",
        "=WORKDAY(DATE(2008,10,1),151,{39778,39786,39834})" => "39938",
        "=YEARFRAC(DATE(2012,1,1),DATE(2012,7,30))" => "0.580555556",
        "=YEARFRAC(DATE(2012,1,1),DATE(2012,7,30),1)" => "0.576502732",
        "=YEARFRAC(DATE(2012,1,1),DATE(2012,7,30),3)" => "0.578082192",
        "=TIME(12,0,0)" => "0.5",
        "=TIME(16,48,10)" => "0.700115741",
        "=HOUR(0.75)" => "18",
        "=MINUTE(\"12:45:00\")" => "45",
        "=SECOND(TIME(1,2,3))" => "3",
        "=WEEKNUM(DATE(2012,3,9))" => "10",
        "=WEEKNUM(DATE(2012,3,9),2)" => "11",
        "=WEEKNUM(DATE(2021,1,1),21)" => "53",
        "=DATEVALUE(\"2024-01-31\")" => "45322",
        "=DATEVALUE(\"31 มกราคม 2567\")" => "45322",
        "=TIMEVALUE(\"6:00 PM\")" => "0.75",
        "=TODAY()=INT(NOW())" => "TRUE",
    );
}

#[test]
fn lookups() {
    let s = sheet(&[
        // VLOOKUP example (density, viscosity, temperature)
        ("A2", "0.457"), ("B2", "3.55"), ("C2", "500"),
        ("A3", "0.525"), ("B3", "3.25"), ("C3", "400"),
        ("A4", "0.606"), ("B4", "2.93"), ("C4", "300"),
        ("A5", "0.675"), ("B5", "2.75"), ("C5", "250"),
        ("A6", "0.746"), ("B6", "2.57"), ("C6", "200"),
        ("A7", "0.835"), ("B7", "2.38"), ("C7", "150"),
        ("A8", "0.946"), ("B8", "2.17"), ("C8", "100"),
        ("A9", "1.09"), ("B9", "1.95"), ("C9", "50"),
        ("A10", "1.29"), ("B10", "1.71"), ("C10", "0"),
        // HLOOKUP example
        ("E1", "Axles"), ("F1", "Bearings"), ("G1", "Bolts"),
        ("E2", "4"), ("F2", "4"), ("G2", "9"),
        ("E3", "5"), ("F3", "7"), ("G3", "10"),
        ("E4", "6"), ("F4", "8"), ("G4", "11"),
        // MATCH example
        ("I2", "25"), ("I3", "38"), ("I4", "40"), ("I5", "41"),
        // INDEX example
        ("K2", "Apples"), ("L2", "Lemons"), ("K3", "Bananas"), ("L3", "Pears"),
        // LOOKUP example
        ("N2", "4.14"), ("O2", "red"), ("N3", "4.19"), ("O3", "orange"), ("N4", "5.17"), ("O4", "yellow"), ("N5", "5.77"), ("O5", "green"), ("N6", "6.39"), ("O6", "blue"),
        // exact lookups with text
        ("Q2", "101"), ("R2", "สมชาย"), ("Q3", "102"), ("R3", "สมหญิง"), ("Q4", "103"), ("R4", "มานี"),
    ]);
    check!(&s;
        "=VLOOKUP(1,A2:C10,2)" => "2.17",
        "=VLOOKUP(1,A2:C10,3,TRUE)" => "100",
        "=VLOOKUP(0.7,A2:C10,3,FALSE)" => "#N/A",
        "=VLOOKUP(0.1,A2:C10,2,TRUE)" => "#N/A",
        "=VLOOKUP(2,A2:C10,2,TRUE)" => "1.71",
        "=VLOOKUP(1,A2:C10,4)" => "#REF!",
        "=VLOOKUP(103,Q2:R4,2,FALSE)" => "มานี",
        "=VLOOKUP(\"1*\",{\"abc\",1;\"1x\",2},2,FALSE)" => "2",
        "=HLOOKUP(\"Axles\",E1:G4,2,TRUE)" => "4",
        "=HLOOKUP(\"Bearings\",E1:G4,3,FALSE)" => "7",
        "=HLOOKUP(\"B\",E1:G4,3,TRUE)" => "5",
        "=HLOOKUP(\"Bolts\",E1:G4,4)" => "11",
        "=MATCH(39,I2:I5,1)" => "2",
        "=MATCH(41,I2:I5,0)" => "4",
        "=MATCH(40,I2:I5,-1)" => "#N/A",
        "=MATCH(\"b*\",{\"apple\",\"banana\"},0)" => "2",
        "=INDEX(K2:L3,2,2)" => "Pears",
        "=INDEX(K2:L3,2,1)" => "Bananas",
        "=INDEX({1,2;3,4},0,2)" => "2",
        "=SUM(INDEX({1,2;3,4},0,2))" => "6",
        "=INDEX(I2:I5,3)" => "40",
        "=INDEX(K2:L3,3,1)" => "#REF!",
        "=INDEX(R2:R4,MATCH(102,Q2:Q4,0))" => "สมหญิง",
        "=CHOOSE(2,\"1st\",\"2nd\",\"3rd\")" => "2nd",
        "=CHOOSE(4,\"a\",\"b\")" => "#VALUE!",
        "=LOOKUP(4.19,N2:N6,O2:O6)" => "orange",
        "=LOOKUP(5.75,N2:N6,O2:O6)" => "yellow",
        "=LOOKUP(7.66,N2:N6,O2:O6)" => "blue",
        "=LOOKUP(0,N2:N6,O2:O6)" => "#N/A",
        "=XLOOKUP(102,Q2:Q4,R2:R4)" => "สมหญิง",
        "=XLOOKUP(999,Q2:Q4,R2:R4)" => "#N/A",
        "=XLOOKUP(999,Q2:Q4,R2:R4,\"ไม่พบ\")" => "ไม่พบ",
        "=XLOOKUP(102.5,Q2:Q4,R2:R4,,-1)" => "สมหญิง",
        "=XLOOKUP(102.5,Q2:Q4,R2:R4,,1)" => "มานี",
        "=ROW(C10)" => "10",
        "=COLUMN(D1)" => "4",
        "=ROWS(A1:C4)" => "4",
        "=COLUMNS(A1:C4)" => "3",
    );
}

#[test]
fn finance() {
    let s = sheet(&[]);
    close("=PMT(0.08/12,10,10000)", &s, -1037.032089, 1e-5);
    close("=PMT(0.08/12,10,10000,0,1)", &s, -1030.164327, 1e-5);
    close("=PMT(0.06/12,18*12,0,50000)", &s, -129.0811609, 1e-6);
    close("=FV(0.06/12,10,-200,-500,1)", &s, 2581.403374, 1e-5);
    close("=FV(0.12/12,12,-1000)", &s, 12682.50301, 1e-5);
    close("=PV(0.08/12,12*20,500,,0)", &s, -59777.14585, 1e-4);
    close("=NPER(0.12/12,-100,-1000,10000,1)", &s, 59.6738657, 1e-6);
    close("=NPER(0.12/12,-100,-1000)", &s, -9.57859404, 1e-6);
    close("=RATE(4*12,-200,8000)", &s, 0.007701472, 1e-8);
    close("=NPV(0.1,-10000,3000,4200,6800)", &s, 1188.443412, 1e-5);
    close("=IRR({-70000,12000,15000,18000,21000,26000})", &s, 0.086630948, 1e-8);
    close("=IRR({-70000,12000,15000,18000,21000})", &s, -0.021244848, 1e-8);
    close("=IPMT(0.1/12,1,3*12,8000)", &s, -66.66666667, 1e-6);
    close("=IPMT(0.1,3,3,8000)", &s, -292.4471299, 1e-6);
    close("=PPMT(0.1/12,1,2*12,2000)", &s, -75.62318601, 1e-6);
    close("=PPMT(0.08,10,10,200000)", &s, -27598.05346, 1e-4);
}

#[test]
fn workbook_features() {
    // Chains, cycles, other sheets, whole columns, implicit intersection, SUBTOTAL.
    let mut s1 = sheet(&[("A1", "10"), ("A2", "=A1*2"), ("A3", "=A2+A1"), ("B1", "=C1+1"), ("C1", "=B1"), ("D1", "=SUBTOTAL(9,A1:A2)"), ("D2", "5"), ("D3", "=SUBTOTAL(9,D1:D2)")]);
    for r in 4..=3000 {
        s1.insert(format!("E{r}"), format!("=E{}+1", r - 1));
    }
    s1.insert("E3".into(), "1".into());
    let s2 = sheet(&[("A1", "=Sheet1!A3*2"), ("A2", "=SUM('งบ 2567'!B1:B3)"), ("A3", "=Nope!A1")]);
    let s3 = sheet(&[("B1", "1"), ("B2", "2"), ("B3", "3"), ("C2", "=B1:B3"), ("C9", "=B1:B3")]);
    let out = recalculate_workbook(&[("Sheet1".into(), s1), ("Sheet2".into(), s2), ("งบ 2567".into(), s3)]);
    assert_eq!(out[0]["A3"], "30");
    assert_eq!(out[0]["B1"], "#CYCLE!");
    assert_eq!(out[0]["D1"], "30");
    assert_eq!(out[0]["D3"], "5");
    assert_eq!(out[0]["E3000"], "2998");
    assert_eq!(out[1]["A1"], "60");
    assert_eq!(out[1]["A2"], "6");
    assert_eq!(out[1]["A3"], "#REF!");
    assert_eq!(out[2]["C2"], "2");
    assert_eq!(out[2]["C9"], "#VALUE!");
    // Typed entries show as typed; plain numbers in General format.
    let t = recalculate_sheet(&sheet(&[("A1", "1,234"), ("A2", "50%"), ("A3", "'007"), ("A4", "true"), ("A5", "=A1+A2"), ("A6", "ข้อความ")]));
    assert_eq!(t["A1"], "1234");
    assert_eq!(t["A2"], "50%");
    assert_eq!(t["A3"], "007");
    assert_eq!(t["A4"], "TRUE");
    assert_eq!(t["A5"], "1234.5");
    assert_eq!(t["A6"], "ข้อความ");
}

#[test]
fn array_formulas_in_sumproduct() {
    let s = sheet(&[
        ("A1", "ก"), ("A2", "ข"), ("A3", "ก"), ("A4", "ค"),
        ("B1", "10"), ("B2", "20"), ("B3", "30"), ("B4", "40"),
        ("C1", "apple pie"), ("C2", "banana"), ("C3", "apple"), ("C4", "cherry"),
    ]);
    check!(&s;
        "=SUMPRODUCT((A1:A4=\"ก\")*B1:B4)" => "40",
        "=SUMPRODUCT(--(B1:B4>15))" => "3",
        "=SUMPRODUCT(--ISNUMBER(SEARCH(\"apple\",C1:C4)))" => "2",
        "=SUMPRODUCT((A1:A4=\"ก\")*(B1:B4>15))" => "1",
        "=SUM(IF(A1:A4=\"ก\",B1:B4,0))" => "40",
        "=SUMPRODUCT(LEN(C1:C4))" => "26",
    );
}

#[test]
fn baht_text_words() {
    assert_eq!(thai_baht_text(0.0), "ศูนย์บาทถ้วน");
    assert_eq!(thai_baht_text(459.0), "สี่ร้อยห้าสิบเก้าบาทถ้วน");
    assert_eq!(thai_baht_text(21.25), "ยี่สิบเอ็ดบาทยี่สิบห้าสตางค์");
    assert_eq!(thai_baht_text(-5.0), "ลบห้าบาทถ้วน");
}

#[test]
fn number_formats_of_cells() {
    let cells = sheet(&[("A1", "1090"), ("A2", "0.256"), ("A3", "=A1*2"), ("A4", "45322"), ("A5", "ข้อความ")]);
    let fmts: BTreeMap<String, String> = [("A1", "#,##0.00"), ("A2", "0%"), ("A3", "#,##0"), ("A4", "d mmm bbbb"), ("A5", "0.00")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let out = recalculate_workbook_formatted(&[("Sheet1".into(), cells)], &[fmts]);
    assert_eq!(out[0]["A1"], "1,090.00");
    assert_eq!(out[0]["A2"], "26%");
    assert_eq!(out[0]["A3"], "2,180");
    assert_eq!(out[0]["A4"], "31 Jan 2567");
    assert_eq!(out[0]["A5"], "ข้อความ");
}
