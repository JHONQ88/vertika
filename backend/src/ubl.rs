use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use rust_decimal::Decimal;
use std::io::{Cursor, Read};
use zip::ZipArchive;

#[derive(Debug, Clone)]
pub struct ParsedUblInvoice {
    pub numero: String,
    pub fecha: String,
    pub emisor: String,
    pub emisor_nit: String,
    pub adquirente_nit: String,
    pub cufe: Option<String>,
    pub subtotal: Decimal,
    pub iva: Decimal,
    pub otros_impuestos: Decimal,
    pub total: Decimal,
    pub descripcion: String,
}

#[derive(Debug, Clone)]
pub struct InboundXmlFile {
    pub filename: String,
    pub xml: String,
}

fn decode_xml_entities(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn strip_cdata(raw: &str) -> &str {
    if let Some(start) = raw.find("<![CDATA[") {
        let rest = &raw[start + 9..];
        if let Some(end) = rest.find("]]>") {
            return &rest[..end];
        }
    }
    raw
}

fn is_tag_boundary(ch: Option<char>) -> bool {
    matches!(ch, None | Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('/'))
}

fn find_open_tag(xml: &str, local_name: &str, from: usize) -> Option<(usize, usize, String)> {
    let bytes = xml.as_bytes();
    let len = bytes.len();
    let mut i = from;
    let target_lower = local_name.to_ascii_lowercase();

    while i < len {
        let Some(rel_lt) = xml[i..].find('<') else {
            break;
        };
        let lt = i + rel_lt;
        if xml[lt..].starts_with("<!--") || xml[lt..].starts_with("<!") || xml[lt..].starts_with("<?") {
            i = lt + 1;
            continue;
        }
        if xml[lt..].starts_with("</") {
            i = lt + 2;
            continue;
        }
        let Some(rel_gt) = xml[lt..].find('>') else {
            break;
        };
        let gt = lt + rel_gt;
        let inside = &xml[lt + 1..gt];
        let trimmed = inside.trim_start();
        let name_end = trimmed
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(trimmed.len());
        let full_name = &trimmed[..name_end];
        let local = full_name.rsplit(':').next().unwrap_or(full_name);

        if local.eq_ignore_ascii_case(&target_lower) {
            let attrs = trimmed[name_end..].to_string();
            return Some((lt, gt + 1, attrs));
        }
        i = gt + 1;
    }
    None
}

fn find_close_tag(xml: &str, local_name: &str, from: usize) -> Option<(usize, usize)> {
    let target_lower = local_name.to_ascii_lowercase();
    let mut i = from;
    while i < xml.len() {
        let Some(rel_close) = xml[i..].find("</") else {
            break;
        };
        let lt = i + rel_close;
        let Some(rel_gt) = xml[lt..].find('>') else {
            break;
        };
        let gt = lt + rel_gt;
        let full_name = xml[lt + 2..gt].trim();
        let local = full_name.rsplit(':').next().unwrap_or(full_name);
        if local.eq_ignore_ascii_case(&target_lower)
            && is_tag_boundary(xml[lt + 2 + full_name.len()..].chars().next())
        {
            return Some((lt, gt + 1));
        }
        i = gt + 1;
    }
    None
}

fn extract_block_range(xml: &str, local_name: &str, from: usize) -> Option<(usize, usize, String, String)> {
    let (open_start, body_start, attrs) = find_open_tag(xml, local_name, from)?;
    if attrs.trim_end().ends_with('/') {
        return Some((open_start, body_start, attrs, String::new()));
    }
    let (close_start, close_end) = find_close_tag(xml, local_name, body_start)?;
    Some((open_start, close_end, attrs, xml[body_start..close_start].to_string()))
}

fn extract_block(xml: &str, local_name: &str) -> Option<String> {
    extract_block_range(xml, local_name, 0).map(|(_, _, _, body)| body)
}

fn extract_all_blocks(xml: &str, local_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some((_, end, _, body)) = extract_block_range(xml, local_name, cursor) {
        out.push(body);
        if end <= cursor {
            break;
        }
        cursor = end;
    }
    out
}

fn strip_blocks(xml: &str, local_name: &str) -> String {
    let mut current = xml.to_string();
    while let Some((start, end, _, _)) = extract_block_range(&current, local_name, 0) {
        if end <= start {
            break;
        }
        current.replace_range(start..end, "");
    }
    current
}

fn extract_first_tag(xml: &str, local_name: &str) -> Option<String> {
    let (_, _, _, body) = extract_block_range(xml, local_name, 0)?;
    let val = decode_xml_entities(strip_cdata(&body)).trim().to_string();
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

fn extract_tag_with_attr(xml: &str, local_name: &str) -> Option<(String, String)> {
    let (_, _, attrs, body) = extract_block_range(xml, local_name, 0)?;
    let val = decode_xml_entities(strip_cdata(&body)).trim().to_string();
    Some((val, attrs))
}

fn extract_scheme_id_attr(attrs: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let pos = lower.find("schemeid")?;
    let rest = &attrs[pos + "schemeid".len()..];
    let eq = rest.find('=')?;
    let after_eq = rest[eq + 1..].trim_start();
    let quote = after_eq.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let val_end = after_eq[1..].find(quote)?;
    let digits: String = after_eq[1..1 + val_end].chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

fn parse_amount(raw: Option<&str>) -> Decimal {
    let Some(raw) = raw else {
        return Decimal::ZERO;
    };
    let mut cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        return Decimal::ZERO;
    }
    let last_comma = cleaned.rfind(',');
    let last_dot = cleaned.rfind('.');
    if let Some(lc) = last_comma {
        if last_dot.is_none_or(|ld| lc > ld) && cleaned.len().saturating_sub(lc + 1) <= 2 {
            cleaned = cleaned.replace('.', "").replace(',', ".");
        } else {
            cleaned = cleaned.replace(',', "");
        }
    }
    cleaned
        .parse::<Decimal>()
        .map(|d| d.round_dp(0))
        .unwrap_or(Decimal::ZERO)
}

fn unwrap_attached_invoice(raw_xml: &str) -> String {
    if !raw_xml.to_ascii_lowercase().contains("attacheddocument") {
        return raw_xml.to_string();
    }
    let mut cursor = 0;
    while let Some(rel) = raw_xml[cursor..].find("<![CDATA[") {
        let start = cursor + rel + 9;
        let Some(end_rel) = raw_xml[start..].find("]]>") else {
            break;
        };
        let inner = raw_xml[start..start + end_rel].trim();
        let inner_lower = inner.to_ascii_lowercase();
        if inner_lower.contains("<invoice")
            || inner_lower.contains(":invoice")
            || inner_lower.contains("<creditnote")
            || inner_lower.contains(":creditnote")
        {
            return inner.to_string();
        }
        cursor = start + end_rel + 3;
    }
    let decoded = decode_xml_entities(raw_xml);
    let lower = decoded.to_ascii_lowercase();
    if let Some(pos) = lower.find("<invoice").or_else(|| lower.find("<creditnote")) {
        return decoded[pos..].to_string();
    }
    raw_xml.to_string()
}

pub fn normalize_nit_base(nit: &str) -> String {
    let base = nit.split('-').next().unwrap_or(nit);
    base.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn suggest_expense_account(texto: &str) -> &'static str {
    let s = texto.to_lowercase();
    if s.contains("vigilancia") || s.contains("seguridad") || s.contains("celadur") {
        "513505"
    } else if s.contains("aseo") || s.contains("limpieza") || s.contains("desinfecci") {
        "513510"
    } else if s.contains("energía")
        || s.contains("energia")
        || s.contains("eléctric")
        || s.contains("electric")
        || s.contains("enel")
        || s.contains("codensa")
    {
        "513525"
    } else if s.contains("acueducto") || s.contains("agua") || s.contains("alcantarillado") || s.contains("eaab") {
        "513530"
    } else if s.contains("gas natural") || s.contains("vanti") {
        "513535"
    } else if s.contains("internet") || s.contains("teléfono") || s.contains("telefono") || s.contains("comunicaci") {
        "513540"
    } else if s.contains("ascensor") || s.contains("elevador") {
        "514505"
    } else if s.contains("jardín") || s.contains("jardin") || s.contains("poda") || s.contains("zonas verdes") {
        "514515"
    } else if s.contains("planta") || s.contains("bomba") || s.contains("mantenimiento") || s.contains("zonas comunes") {
        "514510"
    } else if s.contains("seguro") || s.contains("póliza") || s.contains("poliza") {
        "513010"
    } else if s.contains("honorario")
        || s.contains("contador")
        || s.contains("revisor")
        || s.contains("abogado")
        || s.contains("jurídic")
        || s.contains("juridic")
    {
        "511005"
    } else {
        "519510"
    }
}

pub fn parse_ubl_invoice(xml_text: &str) -> Result<ParsedUblInvoice, String> {
    let trimmed = xml_text.trim().trim_start_matches('\u{feff}');
    if !trimmed.starts_with('<') {
        return Err("El archivo no contiene XML válido.".into());
    }

    let invoice_xml = unwrap_attached_invoice(trimmed);
    let without_lines = strip_blocks(&strip_blocks(&invoice_xml, "InvoiceLine"), "CreditNoteLine");
    let header_only = strip_blocks(
        &strip_blocks(
            &strip_blocks(&without_lines, "AccountingSupplierParty"),
            "AccountingCustomerParty",
        ),
        "UBLExtensions",
    );

    let numero = extract_first_tag(&header_only, "ID").unwrap_or_else(|| "FE-SIN-NUM".into());
    let raw_fecha = extract_first_tag(&header_only, "IssueDate")
        .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string());
    let fecha = if raw_fecha.len() >= 10
        && raw_fecha.as_bytes()[4] == b'-'
        && raw_fecha.as_bytes()[7] == b'-'
    {
        raw_fecha[..10].to_string()
    } else {
        chrono::Utc::now().format("%Y-%m-%d").to_string()
    };
    let cufe = extract_first_tag(&header_only, "UUID");

    let supplier_block = extract_block(&invoice_xml, "AccountingSupplierParty").unwrap_or_default();
    let emisor = extract_first_tag(&supplier_block, "RegistrationName")
        .or_else(|| extract_first_tag(&supplier_block, "Name"))
        .unwrap_or_else(|| "Proveedor externo".into());

    let emisor_nit = match extract_tag_with_attr(&supplier_block, "CompanyID") {
        Some((val, attrs)) if !val.is_empty() => {
            if !val.contains('-') {
                if let Some(dv) = extract_scheme_id_attr(&attrs) {
                    format!("{val}-{dv}")
                } else {
                    val
                }
            } else {
                val
            }
        }
        _ => "Sin NIT".into(),
    };

    let customer_block = extract_block(&invoice_xml, "AccountingCustomerParty").unwrap_or_default();
    let adquirente_nit = extract_first_tag(&customer_block, "CompanyID").unwrap_or_default();

    let monetary_block = extract_block(&without_lines, "LegalMonetaryTotal").unwrap_or_else(|| without_lines.clone());
    let subtotal = parse_amount(extract_first_tag(&monetary_block, "LineExtensionAmount").as_deref());
    let payable = parse_amount(extract_first_tag(&monetary_block, "PayableAmount").as_deref());

    let mut iva = Decimal::ZERO;
    let mut otros_impuestos = Decimal::ZERO;
    let mut fallback_tax = Decimal::ZERO;
    for tb in extract_all_blocks(&without_lines, "TaxTotal") {
        let amt = parse_amount(extract_first_tag(&tb, "TaxAmount").as_deref());
        if amt <= Decimal::ZERO {
            continue;
        }
        let scheme_block = extract_block(&tb, "TaxScheme").unwrap_or_default();
        let scheme_id = extract_first_tag(&scheme_block, "ID").unwrap_or_default();
        let scheme_name = extract_first_tag(&scheme_block, "Name")
            .unwrap_or_default()
            .to_uppercase();
        if scheme_id == "01" || scheme_name == "IVA" {
            iva += amt;
        } else if !scheme_id.is_empty() || !scheme_name.is_empty() {
            otros_impuestos += amt;
        } else if fallback_tax == Decimal::ZERO {
            fallback_tax = amt;
        }
    }
    if iva == Decimal::ZERO && otros_impuestos == Decimal::ZERO && fallback_tax > Decimal::ZERO {
        iva = fallback_tax;
    }

    let total = if payable > Decimal::ZERO {
        payable
    } else {
        subtotal + iva + otros_impuestos
    };
    let final_subtotal = if subtotal > Decimal::ZERO {
        subtotal
    } else {
        (total - iva - otros_impuestos).max(Decimal::ZERO)
    };

    if final_subtotal <= Decimal::ZERO && total <= Decimal::ZERO {
        return Err("No se encontraron montos válidos (LineExtensionAmount / PayableAmount) en el XML.".into());
    }

    let diff_extra = total - final_subtotal - iva - otros_impuestos;
    if diff_extra > Decimal::ZERO {
        otros_impuestos += diff_extra;
    }

    let first_line_desc = extract_all_blocks(&invoice_xml, "InvoiceLine")
        .into_iter()
        .chain(extract_all_blocks(&invoice_xml, "CreditNoteLine"))
        .find_map(|lb| extract_first_tag(&lb, "Description"));

    let descripcion = match first_line_desc {
        Some(desc) => format!("{desc} · {emisor}"),
        None => format!("Factura {numero} · {emisor}"),
    };

    Ok(ParsedUblInvoice {
        numero,
        fecha,
        emisor,
        emisor_nit,
        adquirente_nit,
        cufe,
        subtotal: final_subtotal,
        iva,
        otros_impuestos,
        total,
        descripcion,
    })
}

pub fn extract_xml_from_attachment(filename: &str, content_base64: Option<&str>, content_text: Option<&str>) -> Result<Vec<InboundXmlFile>, String> {
    let lower = filename.trim().to_ascii_lowercase();
    if let Some(txt) = content_text {
        let trimmed = txt.trim();
        if trimmed.starts_with('<') && (lower.ends_with(".xml") || lower.is_empty()) {
            return Ok(vec![InboundXmlFile {
                filename: if filename.is_empty() { "factura.xml".into() } else { filename.to_string() },
                xml: trimmed.to_string(),
            }]);
        }
    }

    let Some(b64) = content_base64 else {
        return Ok(Vec::new());
    };
    let clean_b64: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
    if clean_b64.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = BASE64
        .decode(clean_b64.as_bytes())
        .map_err(|e| format!("Adjunto base64 inválido ({filename}): {e}"))?;

    if lower.ends_with(".xml") || (!lower.ends_with(".zip") && bytes.starts_with(b"<")) {
        let xml = String::from_utf8_lossy(&bytes).to_string();
        return Ok(vec![InboundXmlFile {
            filename: filename.to_string(),
            xml,
        }]);
    }

    if lower.ends_with(".zip") || bytes.starts_with(b"PK\x03\x04") {
        let reader = Cursor::new(bytes);
        let mut archive = ZipArchive::new(reader)
            .map_err(|e| format!("ZIP inválido ({filename}): {e}"))?;
        let mut xmls = Vec::new();
        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| format!("Error leyendo entrada ZIP: {e}"))?;
            let entry_name = file.name().to_string();
            if entry_name.to_ascii_lowercase().ends_with(".xml") && file.size() <= 4 * 1024 * 1024 {
                let mut buf = String::new();
                if file.read_to_string(&mut buf).is_ok() && buf.trim_start().starts_with('<') {
                    xmls.push(InboundXmlFile {
                        filename: entry_name,
                        xml: buf,
                    });
                }
            }
        }
        return Ok(xmls);
    }

    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    const SAMPLE_UBL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<AttachedDocument xmlns="urn:oasis:names:specification:ubl:schema:xsd:AttachedDocument-2">
  <cbc:ID>AD-1</cbc:ID>
  <cac:Attachment>
    <cac:ExternalReference>
      <cbc:Description><![CDATA[
        <Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2">
          <cbc:ID>FE-9012</cbc:ID>
          <cbc:UUID>cufe-abc-123456</cbc:UUID>
          <cbc:IssueDate>2026-11-18</cbc:IssueDate>
          <cac:AccountingSupplierParty>
            <cac:Party>
              <cac:PartyTaxScheme>
                <cbc:RegistrationName>Ascensores Andinos S.A.S.</cbc:RegistrationName>
                <cbc:CompanyID schemeID="4">900555111</cbc:CompanyID>
              </cac:PartyTaxScheme>
            </cac:Party>
          </cac:AccountingSupplierParty>
          <cac:AccountingCustomerParty>
            <cac:Party>
              <cac:PartyTaxScheme>
                <cbc:CompanyID>900123456</cbc:CompanyID>
              </cac:PartyTaxScheme>
            </cac:Party>
          </cac:AccountingCustomerParty>
          <cac:TaxTotal>
            <cbc:TaxAmount>190000.00</cbc:TaxAmount>
            <cac:TaxScheme><cbc:ID>01</cbc:ID><cbc:Name>IVA</cbc:Name></cac:TaxScheme>
          </cac:TaxTotal>
          <cac:LegalMonetaryTotal>
            <cbc:LineExtensionAmount>1000000.00</cbc:LineExtensionAmount>
            <cbc:PayableAmount>1190000.00</cbc:PayableAmount>
          </cac:LegalMonetaryTotal>
          <cac:InvoiceLine>
            <cbc:ID>1</cbc:ID>
            <cbc:LineExtensionAmount>1000000.00</cbc:LineExtensionAmount>
            <cac:Item><cbc:Description>Mantenimiento preventivo ascensores</cbc:Description></cac:Item>
          </cac:InvoiceLine>
        </Invoice>
      ]]></cbc:Description>
    </cac:ExternalReference>
  </cac:Attachment>
</AttachedDocument>"#;

    #[test]
    fn parses_dian_attached_document_and_zip() {
        let parsed = parse_ubl_invoice(SAMPLE_UBL).expect("UBL válido");
        assert_eq!(parsed.numero, "FE-9012");
        assert_eq!(parsed.fecha, "2026-11-18");
        assert_eq!(parsed.emisor, "Ascensores Andinos S.A.S.");
        assert_eq!(parsed.emisor_nit, "900555111-4");
        assert_eq!(parsed.adquirente_nit, "900123456");
        assert_eq!(parsed.cufe.as_deref(), Some("cufe-abc-123456"));
        assert_eq!(parsed.subtotal, Decimal::from(1_000_000));
        assert_eq!(parsed.iva, Decimal::from(190_000));
        assert_eq!(parsed.total, Decimal::from(1_190_000));
        assert_eq!(suggest_expense_account(&parsed.descripcion), "514505");

        let mut zip_buf = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(Cursor::new(&mut zip_buf));
            writer
                .start_file("fv0900555111.xml", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(SAMPLE_UBL.as_bytes()).unwrap();
            writer.finish().unwrap();
        }
        let b64 = BASE64.encode(&zip_buf);
        let extracted = extract_xml_from_attachment("factura.zip", Some(&b64), None).unwrap();
        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].filename, "fv0900555111.xml");
    }
}
