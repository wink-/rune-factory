use crate::{
    api::{Error, Result, access},
    manifest::FIELDS,
};
use axum::{
    Json,
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use rust_xlsxwriter::{Format, Workbook};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Export {
    ids: Vec<String>,
    format: String,
}
const HEADERS: [&str; 7] = [
    "Shipment",
    "Customer",
    "Destination",
    "Service",
    "Status",
    "Units",
    "Freight",
];
const TEXT: [&str; 5] = ["id", "client", "destination", "mode", "status"];

fn literal(s: &str) -> String {
    if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\n', '\r']) {
        format!("'{s}")
    } else {
        s.to_owned()
    }
}

fn csv_data(rows: &[Value]) -> std::result::Result<Vec<u8>, csv::Error> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    for row in rows {
        let mut fields: Vec<_> = TEXT
            .iter()
            .map(|&k| literal(row[k].as_str().unwrap_or_default()))
            .collect();
        fields.push(row["units"].to_string());
        let n = row["cents"].as_i64().unwrap_or_default();
        fields.push(format!("{}.{:02}", n / 100, n % 100));
        writer.write_record(fields)?;
    }
    writer.into_inner().map_err(|e| e.into_error().into())
}

fn excel(rows: &[Value]) -> std::result::Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    let heading = Format::new()
        .set_bold()
        .set_font_color(0xFFFFFF)
        .set_background_color(0x164C81);
    let currency = Format::new().set_num_format("$#,##0.00");
    sheet.set_freeze_panes(1, 1)?;
    for (j, h) in HEADERS.iter().enumerate() {
        sheet.write_string_with_format(0, j as u16, *h, &heading)?;
        sheet.set_column_width(j as u16, if j == 1 { 25 } else { 18 })?;
    }
    for (i, row) in rows.iter().enumerate() {
        let r = i as u32 + 1;
        for (j, &k) in TEXT.iter().enumerate() {
            sheet.write_string(r, j as u16, row[k].as_str().unwrap_or_default())?;
        }
        sheet.write_number(r, 5, row["units"].as_f64().unwrap_or_default())?;
        sheet.write_number_with_format(
            r,
            6,
            row["cents"].as_f64().unwrap_or_default() / 100.,
            &currency,
        )?;
    }
    sheet.autofilter(0, 0, rows.len() as u32, 6)?;
    book.save_to_buffer()
}

pub async fn download(headers: HeaderMap, Json(input): Json<Export>) -> Result<Response> {
    let db = access(&headers).await?.db;
    if !(1..=100).contains(&input.ids.len()) || !matches!(input.format.as_str(), "csv" | "xlsx") {
        return Err(Error::Invalid(
            "Choose CSV or Excel and up to 100 shipments",
        ));
    }
    let sql = format!(
        "SELECT row_to_json(m) FROM (SELECT {FIELDS} FROM dispatch_shipments WHERE id=ANY($1) ORDER BY array_position($1,id)) m"
    );
    let rows: Vec<Value> = sqlx::query_scalar(&sql)
        .bind(&input.ids)
        .fetch_all(db)
        .await?;
    if rows.len() != input.ids.len() {
        return Err(Error::Conflict);
    }
    let (mime, bytes) = if input.format == "csv" {
        (
            "text/csv; charset=utf-8",
            csv_data(&rows).map_err(|_| Error::Internal)?,
        )
    } else {
        (
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            tokio::task::spawn_blocking(move || excel(&rows))
                .await
                .map_err(|_| Error::Internal)?
                .map_err(|_| Error::Internal)?,
        )
    };
    let name = format!("attachment; filename=shipments.{}", input.format);
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CONTENT_DISPOSITION, &name),
        ],
        bytes,
    )
        .into_response())
}
#[test]
fn untrusted_spreadsheet_text_is_literal() {
    assert_eq!(literal("  =A1"), "'  =A1");
    assert_eq!(literal("SH-009"), "SH-009");
}
