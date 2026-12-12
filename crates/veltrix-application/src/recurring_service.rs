use crate::dtos::{
    BillLineInput, CreateRecurringTemplateInput, GenerateRecurringResultDto, GeneratedDocumentDto,
    InvoiceLineInput, RecurringTemplateDto, SaveBillInput, SaveInvoiceInput,
};
use crate::purchases_service::PurchasesService;
use crate::sales_service::SalesService;
use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;
use veltrix_domain::{Company, RecurrenceFrequency};
use veltrix_infrastructure::{CompanyRepository, RecurringRepository, RecurringTemplateRow};
use veltrix_shared::VeltrixError;

/// Upper bound of catch-up documents per template per run, so a template left
/// idle for years cannot flood the books with drafts.
const MAX_CATCH_UP_PER_TEMPLATE: usize = 12;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplatePayload {
    vendor_reference: Option<String>,
    notes: Option<String>,
    #[serde(default)]
    invoice_lines: Vec<InvoiceLineInput>,
    #[serde(default)]
    bill_lines: Vec<BillLineInput>,
}

async fn require_active_company(pool: &SqlitePool) -> Result<Company, VeltrixError> {
    CompanyRepository::get_active(pool)
        .await?
        .ok_or_else(|| VeltrixError::NotFound("No company workspace is configured yet".into()))
}

fn parse_date(raw: &str, field: &str) -> Result<NaiveDate, VeltrixError> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").map_err(|_| {
        VeltrixError::Validation(format!(
            "Invalid date for {field}: expected YYYY-MM-DD, got '{raw}'"
        ))
    })
}

fn to_dto(row: &RecurringTemplateRow) -> RecurringTemplateDto {
    let line_count = serde_json::from_str::<TemplatePayload>(&row.payload_json)
        .map(|p| {
            if row.kind == "invoice" {
                p.invoice_lines.len()
            } else {
                p.bill_lines.len()
            }
        })
        .unwrap_or(0);
    RecurringTemplateDto {
        id: row.id.clone(),
        kind: row.kind.clone(),
        name: row.name.clone(),
        party_id: row.party_id.clone(),
        frequency: row.frequency.clone(),
        next_run_date: row.next_run_date.clone(),
        end_date: row.end_date.clone(),
        due_days: row.due_days,
        is_active: row.is_active,
        last_generated_on: row.last_generated_on.clone(),
        line_count,
    }
}

pub struct RecurringService;

impl RecurringService {
    pub async fn list_templates(
        pool: &SqlitePool,
    ) -> Result<Vec<RecurringTemplateDto>, VeltrixError> {
        let company = require_active_company(pool).await?;
        let rows = RecurringRepository::list(pool, company.id).await?;
        Ok(rows.iter().map(to_dto).collect())
    }

    pub async fn create_template(
        pool: &SqlitePool,
        input: CreateRecurringTemplateInput,
    ) -> Result<RecurringTemplateDto, VeltrixError> {
        let company = require_active_company(pool).await?;

        let kind = input.kind.trim().to_string();
        if kind != "invoice" && kind != "bill" {
            return Err(VeltrixError::Validation(
                "Recurring kind must be 'invoice' or 'bill'".into(),
            ));
        }
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(VeltrixError::Validation(
                "Recurring template name is required".into(),
            ));
        }
        Uuid::parse_str(input.party_id.trim()).map_err(|_| {
            VeltrixError::Validation(if kind == "invoice" {
                "Invalid customer selection".into()
            } else {
                "Invalid vendor selection".into()
            })
        })?;
        let frequency = RecurrenceFrequency::parse(input.frequency.trim())?;
        let start = parse_date(&input.start_date, "start date")?;
        let end = input
            .end_date
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| parse_date(s, "end date"))
            .transpose()?;
        if let Some(end) = end {
            if end < start {
                return Err(VeltrixError::Validation(
                    "End date cannot be before the start date".into(),
                ));
            }
        }
        if !(0..=365).contains(&input.due_days) {
            return Err(VeltrixError::Validation(
                "Payment terms must be between 0 and 365 days".into(),
            ));
        }
        let line_count = if kind == "invoice" {
            input.invoice_lines.len()
        } else {
            input.bill_lines.len()
        };
        if line_count == 0 {
            return Err(VeltrixError::Validation(
                "A recurring template needs at least one line".into(),
            ));
        }

        let payload = TemplatePayload {
            vendor_reference: input.vendor_reference.filter(|s| !s.trim().is_empty()),
            notes: input.notes.filter(|s| !s.trim().is_empty()),
            invoice_lines: if kind == "invoice" {
                input.invoice_lines
            } else {
                Vec::new()
            },
            bill_lines: if kind == "bill" {
                input.bill_lines
            } else {
                Vec::new()
            },
        };
        let payload_json = serde_json::to_string(&payload)
            .map_err(|e| VeltrixError::Validation(format!("Invalid template lines: {e}")))?;

        let row = RecurringTemplateRow {
            id: Uuid::new_v4().to_string(),
            kind,
            name,
            party_id: input.party_id.trim().to_string(),
            frequency: frequency.as_str().to_string(),
            next_run_date: start.format("%Y-%m-%d").to_string(),
            end_date: end.map(|d| d.format("%Y-%m-%d").to_string()),
            due_days: input.due_days,
            payload_json,
            is_active: true,
            last_generated_on: None,
        };
        RecurringRepository::create(pool, company.id, &row).await?;
        Ok(to_dto(&row))
    }

    pub async fn set_template_active(
        pool: &SqlitePool,
        template_id: &str,
        active: bool,
    ) -> Result<(), VeltrixError> {
        let company = require_active_company(pool).await?;
        RecurringRepository::set_active(pool, company.id, template_id, active).await
    }

    pub async fn delete_template(pool: &SqlitePool, template_id: &str) -> Result<(), VeltrixError> {
        let company = require_active_company(pool).await?;
        RecurringRepository::delete(pool, company.id, template_id).await
    }

    /// Same as [`generate_due`](Self::generate_due) with the date given as
    /// `YYYY-MM-DD`; falls back to the current UTC date when omitted.
    pub async fn generate_due_on(
        pool: &SqlitePool,
        today: Option<String>,
    ) -> Result<GenerateRecurringResultDto, VeltrixError> {
        let date = match today.filter(|s| !s.trim().is_empty()) {
            Some(raw) => parse_date(&raw, "today")?,
            None => chrono::Utc::now().date_naive(),
        };
        Self::generate_due(pool, date).await
    }

    /// Creates **draft** invoices/bills for every template due on or before
    /// `today`. Nothing is posted automatically. A template that fails (for
    /// example because the target period is locked) is left untouched and
    /// reported in `errors`.
    pub async fn generate_due(
        pool: &SqlitePool,
        today: NaiveDate,
    ) -> Result<GenerateRecurringResultDto, VeltrixError> {
        let company = require_active_company(pool).await?;
        let today_s = today.format("%Y-%m-%d").to_string();
        let due = RecurringRepository::list_due(pool, company.id, &today_s).await?;

        let mut result = GenerateRecurringResultDto {
            created: Vec::new(),
            errors: Vec::new(),
        };

        for template in due {
            let frequency = match RecurrenceFrequency::parse(&template.frequency) {
                Ok(f) => f,
                Err(e) => {
                    result.errors.push(format!("{}: {e}", template.name));
                    continue;
                }
            };
            let payload: TemplatePayload = match serde_json::from_str(&template.payload_json) {
                Ok(p) => p,
                Err(e) => {
                    result.errors.push(format!(
                        "{}: stored template is unreadable ({e})",
                        template.name
                    ));
                    continue;
                }
            };
            let end = template
                .end_date
                .as_deref()
                .map(|s| parse_date(s, "end date"))
                .transpose()?;
            let mut run = parse_date(&template.next_run_date, "next run date")?;
            let mut generated = 0usize;

            while run <= today
                && end.is_none_or(|e| run <= e)
                && generated < MAX_CATCH_UP_PER_TEMPLATE
            {
                let run_s = run.format("%Y-%m-%d").to_string();
                let due_s = (run + Duration::days(template.due_days))
                    .format("%Y-%m-%d")
                    .to_string();

                let created = if template.kind == "invoice" {
                    SalesService::save_invoice(
                        pool,
                        SaveInvoiceInput {
                            invoice_id: None,
                            customer_id: template.party_id.clone(),
                            issue_date: run_s.clone(),
                            due_date: due_s,
                            notes: payload.notes.clone(),
                            post_immediately: false,
                            lines: payload.invoice_lines.clone(),
                        },
                    )
                    .await
                    .map(|inv| inv.invoice_number)
                } else {
                    PurchasesService::save_bill(
                        pool,
                        SaveBillInput {
                            bill_id: None,
                            vendor_id: template.party_id.clone(),
                            vendor_reference: payload.vendor_reference.clone(),
                            bill_date: run_s.clone(),
                            due_date: due_s,
                            notes: payload.notes.clone(),
                            post_immediately: false,
                            lines: payload.bill_lines.clone(),
                        },
                    )
                    .await
                    .map(|bill| bill.bill_number)
                };

                match created {
                    Ok(number) => {
                        generated += 1;
                        result.created.push(GeneratedDocumentDto {
                            template_name: template.name.clone(),
                            kind: template.kind.clone(),
                            document_number: number,
                            document_date: run_s.clone(),
                        });
                        run = frequency.next_after(run);
                        let finished = end.is_some_and(|e| run > e);
                        RecurringRepository::advance(
                            pool,
                            company.id,
                            &template.id,
                            &run.format("%Y-%m-%d").to_string(),
                            &run_s,
                            finished,
                        )
                        .await?;
                    }
                    Err(e) => {
                        result
                            .errors
                            .push(format!("{} ({run_s}): {e}", template.name));
                        break;
                    }
                }
            }
        }
        Ok(result)
    }
}
