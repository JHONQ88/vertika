pub mod memory;
pub mod postgres;

use serde::{Deserialize, Serialize};

use crate::auth::{
    self, AdminContadorItem, AdminDeleteCompanyResponse, AdminDeleteUserResponse, AdminOverviewResponse, AdminPlanItem, Role,
    AdminSupportSessionResponse, AdminTenantHealthItem, AuthUser, CreateContadorRequest,
    CreateUserRequest, InviteContadorOutcome, InviteContadorRequest, PortalTokenPayload,
    UpdateAdminPlanRequest, UpdateAdminTenantSubscriptionRequest, UpdateAdminUserRequest,
};
use crate::domain::{
    ledger::{self, CARTERA_ACCOUNTS},
    ApproveResult, ApprovalDecisionInput, ApprovalRequestInput, AuditNoteRequest, BillPeriodRequest, BillPeriodResult, BootstrapDatos, BulkImportCensoRequest,
    BulkImportCensoResult, BulkImportUnitsRequest, BulkImportUnitsResult, ClosePeriodRequest,
    ClosePeriodResult, CopyThirdPartiesRequest, CopyThirdPartiesResult, CreateCompanyRequest,
    CreateCompanyResult, CreateEntryRequest, CreatePreEntryRequest, CreatePreEntryResult,
    CreatePucAccountRequest, FrontendAuditoria, FrontendComprobante, FrontendCopropiedad,
    FrontendEstadoApp, FrontendLinea, FrontendMascota, FrontendPreAsiento, FrontendRubro,
    FrontendAprobacion, FrontendTercero, FrontendUnidad, FrontendVehiculo, ImportUnitRow, LedgerAccount,
    OpenNextPeriodResult, PortalCheckoutRequest, PortalCheckoutResponse, PortalCompanyPublicInfo,
    PortalEmailDispatchItem, PortalEmailTarget, PortalLookupRequest, PortalLookupResponse,
    PortalMovimientoItem, PortalUnitLinkItem, PortalUnitStatement, PostEntryResult,
    RecordPortalDispatchInput, ReopenPeriodResult, ThirdParty, UpdateCompanySettingsRequest, UpsertMascotaRequest,
    UpsertThirdPartyRequest, UpsertUnitRequest, UpsertVehiculoRequest, VoidEntryResult, BulkImportOperacionRequest, BulkImportOperacionResult,
    FrontendMantenimientoPh, FrontendPqrsPh, FrontendReservaZonaPh, UpsertMantenimientoRequest,
    UpsertPqrsRequest, UpsertReservaZonaRequest, BulkImportRecaudosRequest,
    BulkImportRecaudosResult, UpdateUnitCobroRequest, FrontendContratoPolizaPh,
    FrontendPersonalOperativoPh, UpdateRubroBudgetRequest, UpsertRubroRequest,
    BulkImportRubrosRequest, BulkImportRubrosResult, UpsertContratoPolizaRequest,
    UpsertPersonalOperativoRequest, BulkImportBlindajeRequest, BulkImportBlindajeResult,
    InboundEmailWebhookRequest, InboundEmailWebhookResponse,
    CompanyInboundInvoicesResponse,
};
use crate::error::ApiError;
use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::collections::HashMap;

pub enum Store {
    Memory(memory::MemoryRepo),
    Postgres(postgres::PostgresRepo),
}

impl Store {
    pub fn mode(&self) -> &'static str {
        match self {
            Store::Memory(_) => "demo-memory",
            Store::Postgres(_) => "postgres",
        }
    }

    pub fn postgres_enabled(&self) -> bool {
        matches!(self, Store::Postgres(_))
    }

    pub async fn ping_db(&self) -> Result<(), String> {
        match self {
            Store::Memory(_) => Ok(()),
            Store::Postgres(r) => r.ping().await,
        }
    }

    pub async fn authenticate(&self, email: &str, password: &str) -> Result<AuthUser, ApiError> {
        match self {
            Store::Memory(r) => r.authenticate(email, password).await,
            Store::Postgres(r) => r.authenticate(email, password).await,
        }
    }

    pub async fn change_password(
        &self,
        user_id: &str,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.change_password(user_id, current_password, new_password).await,
            Store::Postgres(r) => r.change_password(user_id, current_password, new_password).await,
        }
    }

    pub async fn find_user_for_password_reset(
        &self,
        email: &str,
    ) -> Result<Option<(String, String, String, i32)>, ApiError> {
        match self {
            Store::Memory(r) => r.find_user_for_password_reset(email).await,
            Store::Postgres(r) => r.find_user_for_password_reset(email).await,
        }
    }

    pub async fn find_user_for_password_reset_by_id(
        &self,
        user_id: &str,
    ) -> Result<Option<(String, String, String, i32)>, ApiError> {
        match self {
            Store::Memory(r) => r.find_user_for_password_reset_by_id(user_id).await,
            Store::Postgres(r) => r.find_user_for_password_reset_by_id(user_id).await,
        }
    }

    pub async fn reset_password_by_id(
        &self,
        user_id: &str,
        new_password: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.reset_password_by_id(user_id, new_password).await,
            Store::Postgres(r) => r.reset_password_by_id(user_id, new_password).await,
        }
    }

    /// B5: consumo atómico del enlace de activación/recuperación. Solo gana la
    /// primera llamada cuya `expected_ver` coincide con la actual (UPDATE
    /// condicional / lock); las demás reciben `false` (enlace ya utilizado).
    pub async fn reset_password_if_version(
        &self,
        user_id: &str,
        expected_ver: i32,
        new_password: &str,
    ) -> Result<bool, ApiError> {
        match self {
            Store::Memory(r) => {
                r.reset_password_if_version(user_id, expected_ver, new_password)
                    .await
            }
            Store::Postgres(r) => {
                r.reset_password_if_version(user_id, expected_ver, new_password)
                    .await
            }
        }
    }

    pub async fn revoke_user_sessions(&self, user_id: &str) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.revoke_user_sessions(user_id).await,
            Store::Postgres(r) => r.revoke_user_sessions(user_id).await,
        }
    }

    pub async fn verify_user_session(
        &self,
        user_id: &str,
        token_version: i32,
    ) -> Result<bool, ApiError> {
        match self {
            Store::Memory(r) => r.verify_user_session(user_id, token_version).await,
            Store::Postgres(r) => r.verify_user_session(user_id, token_version).await,
        }
    }

    pub async fn create_user(
        &self,
        req: CreateUserRequest,
        created_by: Option<&str>,
    ) -> Result<AuthUser, ApiError> {
        match self {
            Store::Memory(r) => r.create_user(req, created_by).await,
            Store::Postgres(r) => r.create_user(req, created_by).await,
        }
    }

    pub async fn create_contador(
        &self,
        req: CreateContadorRequest,
        created_by: &str,
    ) -> Result<AuthUser, ApiError> {
        match self {
            Store::Memory(r) => r.create_contador(req, created_by).await,
            Store::Postgres(r) => r.create_contador(req, created_by).await,
        }
    }

    /// Alta autoregistrada pública con rol elegido (CONTADOR o ADMINISTRADOR).
    pub async fn create_self_registered(
        &self,
        req: CreateContadorRequest,
        rol: Role,
    ) -> Result<AuthUser, ApiError> {
        match self {
            Store::Memory(r) => r.create_self_registered(req, rol).await,
            Store::Postgres(r) => r.create_self_registered(req, rol).await,
        }
    }

    pub async fn invite_contador(
        &self,
        req: InviteContadorRequest,
        created_by: &str,
        actor: &str,
    ) -> Result<InviteContadorOutcome, ApiError> {
        match self {
            Store::Memory(r) => r.invite_contador(req, created_by, actor).await,
            Store::Postgres(r) => r.invite_contador(req, created_by, actor).await,
        }
    }

    pub async fn saas_plans(&self) -> Result<Vec<AdminPlanItem>, ApiError> {
        match self {
            Store::Memory(r) => Ok(r.saas_plans_snapshot().await),
            Store::Postgres(r) => r.saas_plans().await,
        }
    }

    /// P2: crea la transacción de suscripción en PENDIENTE con referencia única.
    pub async fn create_subscription_checkout(
        &self,
        user_id: &str,
        plan_codigo: &str,
        metodo: &str,
    ) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => {
                r.create_subscription_checkout(user_id, plan_codigo, metodo)
                    .await
            }
            Store::Postgres(r) => {
                r.create_subscription_checkout(user_id, plan_codigo, metodo)
                    .await
            }
        }
    }

    /// P2: aplica el resultado de la pasarela (webhook simulado o real) de forma
    /// idempotente; al aprobarse activa el plan del usuario (+30 días).
    pub async fn apply_subscription_result(
        &self,
        referencia: &str,
        aprobada: bool,
        metodo: Option<&str>,
        owner_user_id: Option<&str>,
    ) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => {
                r.apply_subscription_result(referencia, aprobada, metodo, owner_user_id)
                    .await
            }
            Store::Postgres(r) => {
                r.apply_subscription_result(referencia, aprobada, metodo, owner_user_id)
                    .await
            }
        }
    }

    /// Cupo por unidades (P4c): unidades actuales, tope del plan de la copropiedad
    /// y llaves existentes `TORRE|NUMERO` normalizadas.
    pub async fn company_unit_quota(
        &self,
        company_id: &str,
    ) -> Result<(usize, i32, Vec<String>), ApiError> {
        match self {
            Store::Memory(r) => r.company_unit_quota(company_id).await,
            Store::Postgres(r) => r.company_unit_quota(company_id).await,
        }
    }

    /// Pagos reportados por residentes («Ya pagué», modo sin pasarela).
    pub async fn reportar_pago(
        &self,
        company_id: &str,
        unit_id: &str,
        req: crate::domain::ReportPaymentRequest,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        match self {
            Store::Memory(r) => r.reportar_pago(company_id, unit_id, req).await,
            Store::Postgres(r) => r.reportar_pago(company_id, unit_id, req).await,
        }
    }

    pub async fn listar_pagos_reportados(
        &self,
        company_id: &str,
        estado: &str,
    ) -> Result<Vec<crate::domain::PagoReportadoOut>, ApiError> {
        match self {
            Store::Memory(r) => r.listar_pagos_reportados(company_id, estado).await,
            Store::Postgres(r) => r.listar_pagos_reportados(company_id, estado).await,
        }
    }

    pub async fn aprobar_pago_reportado(
        &self,
        company_id: &str,
        pago_id: &str,
        actor: &str,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        match self {
            Store::Memory(r) => r.aprobar_pago_reportado(company_id, pago_id, actor).await,
            Store::Postgres(r) => r.aprobar_pago_reportado(company_id, pago_id, actor).await,
        }
    }

    pub async fn rechazar_pago_reportado(
        &self,
        company_id: &str,
        pago_id: &str,
        motivo: &str,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        match self {
            Store::Memory(r) => r.rechazar_pago_reportado(company_id, pago_id, motivo).await,
            Store::Postgres(r) => r.rechazar_pago_reportado(company_id, pago_id, motivo).await,
        }
    }

    /// Órdenes de dispersión persistentes (payouts con acuse).
    pub async fn generar_dispersion(
        &self,
        company_id: &str,
        period: &str,
        actor: &str,
    ) -> Result<crate::domain::GenerarDispersionResult, ApiError> {
        match self {
            Store::Memory(r) => r.generar_dispersion(company_id, period, actor).await,
            Store::Postgres(r) => r.generar_dispersion(company_id, period, actor).await,
        }
    }

    pub async fn listar_dispersion(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Vec<crate::domain::DispersionOrdenOut>, ApiError> {
        match self {
            Store::Memory(r) => r.listar_dispersion(company_id, period).await,
            Store::Postgres(r) => r.listar_dispersion(company_id, period).await,
        }
    }

    pub async fn confirmar_dispersion(
        &self,
        company_id: &str,
        orden_id: &str,
        resultado: &str,
        nota: &str,
        soporte_adjunto: Option<String>,
        actor: &str,
    ) -> Result<crate::domain::DispersionOrdenOut, ApiError> {
        match self {
            Store::Memory(r) => {
                r.confirmar_dispersion(company_id, orden_id, resultado, nota, soporte_adjunto, actor)
                    .await
            }
            Store::Postgres(r) => {
                r.confirmar_dispersion(company_id, orden_id, resultado, nota, soporte_adjunto, actor)
                    .await
            }
        }
    }

    pub async fn admin_overview(&self) -> Result<AdminOverviewResponse, ApiError> {
        match self {
            Store::Memory(r) => r.admin_overview().await,
            Store::Postgres(r) => r.admin_overview().await,
        }
    }

    pub async fn admin_update_user(
        &self,
        target_user_id: &str,
        req: UpdateAdminUserRequest,
    ) -> Result<AdminContadorItem, ApiError> {
        match self {
            Store::Memory(r) => r.admin_update_user(target_user_id, req).await,
            Store::Postgres(r) => r.admin_update_user(target_user_id, req).await,
        }
    }

    pub async fn admin_delete_user(
        &self,
        target_user_id: &str,
        delete_companies: bool,
        delete_created_users: bool,
        only_data: bool,
    ) -> Result<AdminDeleteUserResponse, ApiError> {
        match self {
            Store::Memory(r) => {
                r.admin_delete_user(
                    target_user_id,
                    delete_companies,
                    delete_created_users,
                    only_data,
                )
                .await
            }
            Store::Postgres(r) => {
                r.admin_delete_user(
                    target_user_id,
                    delete_companies,
                    delete_created_users,
                    only_data,
                )
                .await
            }
        }
    }

    pub async fn admin_delete_company(
        &self,
        company_id: &str,
    ) -> Result<AdminDeleteCompanyResponse, ApiError> {
        match self {
            Store::Memory(r) => r.admin_delete_company(company_id).await,
            Store::Postgres(r) => r.admin_delete_company(company_id).await,
        }
    }

    pub async fn admin_update_plan(
        &self,
        codigo: &str,
        req: UpdateAdminPlanRequest,
        actor: &str,
    ) -> Result<AdminPlanItem, ApiError> {
        match self {
            Store::Memory(r) => r.admin_update_plan(codigo, req, actor).await,
            Store::Postgres(r) => r.admin_update_plan(codigo, req, actor).await,
        }
    }

    pub async fn admin_update_tenant_subscription(
        &self,
        company_id: &str,
        req: UpdateAdminTenantSubscriptionRequest,
        actor: &str,
    ) -> Result<AdminTenantHealthItem, ApiError> {
        match self {
            Store::Memory(r) => {
                r.admin_update_tenant_subscription(company_id, req, actor)
                    .await
            }
            Store::Postgres(r) => {
                r.admin_update_tenant_subscription(company_id, req, actor)
                    .await
            }
        }
    }

    pub async fn admin_start_support_session(
        &self,
        company_id: &str,
        reason: &str,
        actor: &str,
    ) -> Result<AdminSupportSessionResponse, ApiError> {
        match self {
            Store::Memory(r) => r.admin_start_support_session(company_id, reason, actor).await,
            Store::Postgres(r) => r.admin_start_support_session(company_id, reason, actor).await,
        }
    }

    pub async fn admin_log_platform_audit(
        &self,
        actor: &str,
        accion: &str,
        detalle: &str,
        empresa_id: Option<&str>,
    ) {
        match self {
            Store::Memory(r) => {
                r.admin_log_platform_audit(actor, accion, detalle, empresa_id)
                    .await;
            }
            Store::Postgres(r) => {
                r.admin_log_platform_audit(actor, accion, detalle, empresa_id)
                    .await;
            }
        }
    }

    pub async fn create_company(
        &self,
        owner_user_id: &str,
        is_super_admin: bool,
        req: CreateCompanyRequest,
        actor: &str,
    ) -> Result<CreateCompanyResult, ApiError> {
        match self {
            Store::Memory(r) => {
                r.create_company(owner_user_id, is_super_admin, req, actor)
                    .await
            }
            Store::Postgres(r) => {
                r.create_company(owner_user_id, is_super_admin, req, actor)
                    .await
            }
        }
    }

    #[allow(dead_code)]
    pub async fn bootstrap(&self) -> Result<Value, ApiError> {
        self.bootstrap_scoped(None, None, false).await
    }

    /// Matriz funcional personalizada de una copropiedad (`None` = usar
    /// valores por defecto del rol).
    pub async fn company_matriz_roles(&self, company_id: &str) -> Result<Option<Value>, ApiError> {
        match self {
            Store::Memory(r) => r.company_matriz_roles(company_id).await,
            Store::Postgres(r) => r.company_matriz_roles(company_id).await,
        }
    }

    pub async fn bootstrap_scoped(
        &self,
        allowed_companies: Option<&[String]>,
        requested_company_id: Option<&str>,
        single_company_only: bool,
    ) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => {
                r.bootstrap_scoped(allowed_companies, requested_company_id, single_company_only)
                    .await
            }
            Store::Postgres(r) => {
                r.bootstrap_scoped(allowed_companies, requested_company_id, single_company_only)
                    .await
            }
        }
    }

    pub async fn get_state(&self) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => r.get_state().await,
            Store::Postgres(r) => r.get_state().await,
        }
    }

    pub async fn put_state(&self, payload: Value) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => r.put_state(payload).await,
            Store::Postgres(r) => r.put_state(payload).await,
        }
    }

    pub async fn reset(&self) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => r.reset().await,
            Store::Postgres(r) => r.reset().await,
        }
    }

    pub async fn list_puc(&self, company_id: Option<&str>) -> Result<Vec<LedgerAccount>, ApiError> {
        match self {
            Store::Memory(r) => r.list_puc(company_id).await,
            Store::Postgres(r) => r.list_puc(company_id).await,
        }
    }

    pub async fn list_third_parties(
        &self,
        company_id: Option<&str>,
    ) -> Result<Vec<ThirdParty>, ApiError> {
        match self {
            Store::Memory(r) => r.list_third_parties(company_id).await,
            Store::Postgres(r) => r.list_third_parties(company_id).await,
        }
    }

    pub async fn create_pre_entry(
        &self,
        req: CreatePreEntryRequest,
        actor: &str,
    ) -> Result<CreatePreEntryResult, ApiError> {
        match self {
            Store::Memory(r) => r.create_pre_entry(req, actor).await,
            Store::Postgres(r) => r.create_pre_entry(req, actor).await,
        }
    }

    pub async fn update_pre_entry_lines(
        &self,
        pre_id: &str,
        lineas: Vec<FrontendLinea>,
    ) -> Result<FrontendPreAsiento, ApiError> {
        match self {
            Store::Memory(r) => r.update_pre_entry_lines(pre_id, lineas).await,
            Store::Postgres(r) => r.update_pre_entry_lines(pre_id, lineas).await,
        }
    }

    pub async fn approve_pre_entry(
        &self,
        pre_id: &str,
        actor: &str,
    ) -> Result<ApproveResult, ApiError> {
        match self {
            Store::Memory(r) => r.approve_pre_entry(pre_id, actor).await,
            Store::Postgres(r) => r.approve_pre_entry(pre_id, actor).await,
        }
    }

    pub async fn reject_pre_entry(
        &self,
        pre_id: &str,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        match self {
            Store::Memory(r) => r.reject_pre_entry(pre_id, actor).await,
            Store::Postgres(r) => r.reject_pre_entry(pre_id, actor).await,
        }
    }

    pub async fn create_entry(
        &self,
        req: CreateEntryRequest,
        actor: &str,
    ) -> Result<PostEntryResult, ApiError> {
        match self {
            Store::Memory(r) => r.create_entry(req, actor).await,
            Store::Postgres(r) => r.create_entry(req, actor).await,
        }
    }

    pub async fn void_entry(
        &self,
        entry_id: &str,
        reason: Option<String>,
        actor: &str,
    ) -> Result<VoidEntryResult, ApiError> {
        match self {
            Store::Memory(r) => r.void_entry(entry_id, reason, actor).await,
            Store::Postgres(r) => r.void_entry(entry_id, reason, actor).await,
        }
    }

    pub async fn close_period(
        &self,
        company_id: &str,
        period: &str,
        req: ClosePeriodRequest,
        actor: &str,
    ) -> Result<ClosePeriodResult, ApiError> {
        match self {
            Store::Memory(r) => r.close_period(company_id, period, req, actor).await,
            Store::Postgres(r) => r.close_period(company_id, period, req, actor).await,
        }
    }

    pub async fn cartera_report(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Vec<CarteraFilaOut>, ApiError> {
        match self {
            Store::Memory(r) => r.cartera_report(company_id, period).await,
            Store::Postgres(r) => r.cartera_report(company_id, period).await,
        }
    }

    pub async fn proveedores_report(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<ProveedoresReportOut, ApiError> {
        match self {
            Store::Memory(r) => r.proveedores_report(company_id, period).await,
            Store::Postgres(r) => r.proveedores_report(company_id, period).await,
        }
    }

    pub async fn ejecucion_report(
        &self,
        company_id: &str,
        period: &str,
        alcance: &str,
    ) -> Result<EjecucionReportOut, ApiError> {
        match self {
            Store::Memory(r) => r.ejecucion_report(company_id, period, alcance).await,
            Store::Postgres(r) => r.ejecucion_report(company_id, period, alcance).await,
        }
    }

    pub async fn resumen_operativo(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<ResumenOperativoOut, ApiError> {
        match self {
            Store::Memory(r) => r.resumen_operativo(company_id, period).await,
            Store::Postgres(r) => r.resumen_operativo(company_id, period).await,
        }
    }

    pub async fn preview_close(
        &self,
        company_id: &str,
        period: &str,
        req: &ClosePeriodRequest,
    ) -> Result<Vec<FrontendLinea>, ApiError> {
        match self {
            Store::Memory(r) => r.preview_close(company_id, period, req).await,
            Store::Postgres(r) => r.preview_close(company_id, period, req).await,
        }
    }

    pub async fn reopen_period(
        &self,
        company_id: &str,
        period: &str,
        actor: &str,
    ) -> Result<ReopenPeriodResult, ApiError> {
        match self {
            Store::Memory(r) => r.reopen_period(company_id, period, actor).await,
            Store::Postgres(r) => r.reopen_period(company_id, period, actor).await,
        }
    }

    pub async fn bill_period(
        &self,
        company_id: &str,
        period: &str,
        req: BillPeriodRequest,
        actor: &str,
    ) -> Result<BillPeriodResult, ApiError> {
        match self {
            Store::Memory(r) => r.bill_period(company_id, period, req, actor).await,
            Store::Postgres(r) => r.bill_period(company_id, period, req, actor).await,
        }
    }

    pub async fn open_next_period(
        &self,
        company_id: &str,
        actor: &str,
    ) -> Result<OpenNextPeriodResult, ApiError> {
        match self {
            Store::Memory(r) => r.open_next_period(company_id, actor).await,
            Store::Postgres(r) => r.open_next_period(company_id, actor).await,
        }
    }

    pub async fn create_unit(
        &self,
        company_id: &str,
        req: UpsertUnitRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        match self {
            Store::Memory(r) => r.create_unit(company_id, req, actor).await,
            Store::Postgres(r) => r.create_unit(company_id, req, actor).await,
        }
    }

    pub async fn update_unit(
        &self,
        company_id: &str,
        unit_id: &str,
        req: UpsertUnitRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        match self {
            Store::Memory(r) => r.update_unit(company_id, unit_id, req, actor).await,
            Store::Postgres(r) => r.update_unit(company_id, unit_id, req, actor).await,
        }
    }

    pub async fn delete_unit(
        &self,
        company_id: &str,
        unit_id: &str,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        match self {
            Store::Memory(r) => r.delete_unit(company_id, unit_id, actor).await,
            Store::Postgres(r) => r.delete_unit(company_id, unit_id, actor).await,
        }
    }

    pub async fn create_third_party(
        &self,
        company_id: &str,
        req: UpsertThirdPartyRequest,
        actor: &str,
    ) -> Result<FrontendTercero, ApiError> {
        match self {
            Store::Memory(r) => r.create_third_party(company_id, req, actor).await,
            Store::Postgres(r) => r.create_third_party(company_id, req, actor).await,
        }
    }

    pub async fn update_third_party(
        &self,
        company_id: &str,
        tp_id: &str,
        req: UpsertThirdPartyRequest,
        actor: &str,
    ) -> Result<FrontendTercero, ApiError> {
        match self {
            Store::Memory(r) => r.update_third_party(company_id, tp_id, req, actor).await,
            Store::Postgres(r) => r.update_third_party(company_id, tp_id, req, actor).await,
        }
    }

    pub async fn copy_third_parties(
        &self,
        target_company_id: &str,
        req: CopyThirdPartiesRequest,
        actor: &str,
    ) -> Result<CopyThirdPartiesResult, ApiError> {
        match self {
            Store::Memory(r) => r.copy_third_parties(target_company_id, req, actor).await,
            Store::Postgres(r) => r.copy_third_parties(target_company_id, req, actor).await,
        }
    }

    pub async fn create_puc_account(
        &self,
        company_id: &str,
        req: CreatePucAccountRequest,
        actor: &str,
    ) -> Result<LedgerAccount, ApiError> {
        match self {
            Store::Memory(r) => r.create_puc_account(company_id, req, actor).await,
            Store::Postgres(r) => r.create_puc_account(company_id, req, actor).await,
        }
    }

    pub async fn update_rubro_budget(
        &self,
        company_id: &str,
        rubro_id: &str,
        req: UpdateRubroBudgetRequest,
        actor: &str,
    ) -> Result<FrontendRubro, ApiError> {
        match self {
            Store::Memory(r) => r.update_rubro_budget(company_id, rubro_id, req, actor).await,
            Store::Postgres(r) => r.update_rubro_budget(company_id, rubro_id, req, actor).await,
        }
    }

    pub async fn create_rubro(
        &self,
        company_id: &str,
        req: UpsertRubroRequest,
        actor: &str,
    ) -> Result<FrontendRubro, ApiError> {
        match self {
            Store::Memory(r) => r.create_rubro(company_id, req, actor).await,
            Store::Postgres(r) => r.create_rubro(company_id, req, actor).await,
        }
    }

    pub async fn delete_rubro(
        &self,
        company_id: &str,
        rubro_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.delete_rubro(company_id, rubro_id, actor).await,
            Store::Postgres(r) => r.delete_rubro(company_id, rubro_id, actor).await,
        }
    }

    pub async fn bulk_import_rubros(
        &self,
        company_id: &str,
        req: BulkImportRubrosRequest,
        actor: &str,
    ) -> Result<BulkImportRubrosResult, ApiError> {
        match self {
            Store::Memory(r) => r.bulk_import_rubros(company_id, req, actor).await,
            Store::Postgres(r) => r.bulk_import_rubros(company_id, req, actor).await,
        }
    }

    pub async fn update_company_settings(
        &self,
        company_id: &str,
        req: UpdateCompanySettingsRequest,
        actor: &str,
    ) -> Result<FrontendCopropiedad, ApiError> {
        match self {
            Store::Memory(r) => r.update_company_settings(company_id, req, actor).await,
            Store::Postgres(r) => r.update_company_settings(company_id, req, actor).await,
        }
    }

    pub async fn get_company_inbound_invoices(
        &self,
        company_id: &str,
    ) -> Result<CompanyInboundInvoicesResponse, ApiError> {
        match self {
            Store::Memory(r) => r.get_company_inbound_invoices(company_id).await,
            Store::Postgres(r) => r.get_company_inbound_invoices(company_id).await,
        }
    }

    pub async fn process_inbound_invoice_email(
        &self,
        req: InboundEmailWebhookRequest,
    ) -> Result<InboundEmailWebhookResponse, ApiError> {
        match self {
            Store::Memory(r) => r.process_inbound_invoice_email(req).await,
            Store::Postgres(r) => r.process_inbound_invoice_email(req).await,
        }
    }

    pub async fn list_portal_links(
        &self,
        company_id: &str,
    ) -> Result<Vec<PortalUnitLinkItem>, ApiError> {
        match self {
            Store::Memory(r) => r.list_portal_links(company_id).await,
            Store::Postgres(r) => r.list_portal_links(company_id).await,
        }
    }

    pub async fn portal_company_info(
        &self,
        slug: &str,
    ) -> Result<PortalCompanyPublicInfo, ApiError> {
        match self {
            Store::Memory(r) => r.portal_company_info(slug).await,
            Store::Postgres(r) => r.portal_company_info(slug).await,
        }
    }

    pub async fn portal_lookup(
        &self,
        req: PortalLookupRequest,
    ) -> Result<PortalLookupResponse, ApiError> {
        match self {
            Store::Memory(r) => r.portal_lookup(req).await,
            Store::Postgres(r) => r.portal_lookup(req).await,
        }
    }

    pub async fn portal_statement(
        &self,
        token: &str,
    ) -> Result<PortalUnitStatement, ApiError> {
        let payload: PortalTokenPayload = auth::verify_portal_token(token)?;
        match self {
            Store::Memory(r) => {
                r.portal_statement(&payload.company_id, &payload.unit_id)
                    .await
            }
            Store::Postgres(r) => {
                r.portal_statement(&payload.company_id, &payload.unit_id)
                    .await
            }
        }
    }

    pub async fn portal_create_checkout(
        &self,
        token: &str,
        req: PortalCheckoutRequest,
        client_ip: &str,
        user_agent: &str,
    ) -> Result<PortalCheckoutResponse, ApiError> {
        let payload: PortalTokenPayload = auth::verify_portal_token(token)?;
        match self {
            Store::Memory(r) => {
                r.portal_create_checkout(&payload.company_id, &payload.unit_id, req, client_ip, user_agent)
                    .await
            }
            Store::Postgres(r) => {
                r.portal_create_checkout(&payload.company_id, &payload.unit_id, req, client_ip, user_agent)
                    .await
            }
        }
    }

    pub async fn get_company_placetopay_config(
        &self,
        company_id: &str,
    ) -> Result<crate::placetopay::PlacetoPayConfig, ApiError> {
        match self {
            Store::Memory(r) => r.get_company_placetopay_config(company_id).await,
            Store::Postgres(r) => r.get_company_placetopay_config(company_id).await,
        }
    }

    pub async fn sync_placetopay_intent_status(
        &self,
        token: &str,
        referencia: &str,
    ) -> Result<Value, ApiError> {
        let payload: PortalTokenPayload = auth::verify_portal_token(token)?;
        match self {
            Store::Memory(r) => {
                r.sync_placetopay_intent_status(&payload.company_id, &payload.unit_id, referencia)
                    .await
            }
            Store::Postgres(r) => {
                r.sync_placetopay_intent_status(&payload.company_id, &payload.unit_id, referencia)
                    .await
            }
        }
    }

    pub async fn sync_wompi_intent_status(
        &self,
        token: &str,
        tx_id: &str,
    ) -> Result<Value, ApiError> {
        let payload: PortalTokenPayload = auth::verify_portal_token(token)?;
        let clean_tx = validate_wompi_tx_id(tx_id)?;
        match self {
            Store::Memory(r) => {
                r.sync_wompi_intent_status(&payload.company_id, &payload.unit_id, &clean_tx)
                    .await
            }
            Store::Postgres(r) => {
                r.sync_wompi_intent_status(&payload.company_id, &payload.unit_id, &clean_tx)
                    .await
            }
        }
    }

    pub async fn handle_placetopay_webhook(
        &self,
        request_id: i64,
        reference: &str,
        status: &str,
        date: &str,
        signature: &str,
        reason: &str,
        tx_id: Option<&str>,
        amount_in_cents: i64,
    ) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => {
                r.handle_placetopay_webhook(
                    request_id,
                    reference,
                    status,
                    date,
                    signature,
                    reason,
                    tx_id,
                    amount_in_cents,
                )
                .await
            }
            Store::Postgres(r) => {
                r.handle_placetopay_webhook(
                    request_id,
                    reference,
                    status,
                    date,
                    signature,
                    reason,
                    tx_id,
                    amount_in_cents,
                )
                .await
            }
        }
    }

    pub async fn apply_approved_payment(
        &self,
        reference: &str,
        pasarela_tx_id: &str,
        amount_in_cents: i64,
        events_checksum: Option<(Vec<String>, i64, String, Value)>,
        allow_sandbox_sim: bool,
    ) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => {
                r.apply_approved_payment(
                    reference,
                    pasarela_tx_id,
                    amount_in_cents,
                    events_checksum.as_ref().map(|(p, t, c, d)| (p.as_slice(), *t, c.as_str(), d)),
                    allow_sandbox_sim,
                )
                .await
            }
            Store::Postgres(r) => {
                r.apply_approved_payment(
                    reference,
                    pasarela_tx_id,
                    amount_in_cents,
                    events_checksum.as_ref().map(|(p, t, c, d)| (p.as_slice(), *t, c.as_str(), d)),
                    allow_sandbox_sim,
                )
                .await
            }
        }
    }

    pub async fn bulk_import_units(
        &self,
        company_id: &str,
        req: BulkImportUnitsRequest,
        actor: &str,
    ) -> Result<BulkImportUnitsResult, ApiError> {
        match self {
            Store::Memory(r) => r.bulk_import_units(company_id, req, actor).await,
            Store::Postgres(r) => r.bulk_import_units(company_id, req, actor).await,
        }
    }

    pub async fn bulk_import_censo(
        &self,
        company_id: &str,
        req: BulkImportCensoRequest,
        actor: &str,
    ) -> Result<BulkImportCensoResult, ApiError> {
        match self {
            Store::Memory(r) => r.bulk_import_censo(company_id, req, actor).await,
            Store::Postgres(r) => r.bulk_import_censo(company_id, req, actor).await,
        }
    }

    pub async fn create_vehicle(
        &self,
        company_id: &str,
        req: UpsertVehiculoRequest,
        actor: &str,
    ) -> Result<FrontendVehiculo, ApiError> {
        match self {
            Store::Memory(r) => r.create_vehicle(company_id, req, actor).await,
            Store::Postgres(r) => r.create_vehicle(company_id, req, actor).await,
        }
    }

    pub async fn update_vehicle(
        &self,
        company_id: &str,
        veh_id: &str,
        req: UpsertVehiculoRequest,
        actor: &str,
    ) -> Result<FrontendVehiculo, ApiError> {
        match self {
            Store::Memory(r) => r.update_vehicle(company_id, veh_id, req, actor).await,
            Store::Postgres(r) => r.update_vehicle(company_id, veh_id, req, actor).await,
        }
    }

    pub async fn delete_vehicle(
        &self,
        company_id: &str,
        veh_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.delete_vehicle(company_id, veh_id, actor).await,
            Store::Postgres(r) => r.delete_vehicle(company_id, veh_id, actor).await,
        }
    }

    pub async fn create_pet(
        &self,
        company_id: &str,
        req: UpsertMascotaRequest,
        actor: &str,
    ) -> Result<FrontendMascota, ApiError> {
        match self {
            Store::Memory(r) => r.create_pet(company_id, req, actor).await,
            Store::Postgres(r) => r.create_pet(company_id, req, actor).await,
        }
    }

    pub async fn update_pet(
        &self,
        company_id: &str,
        pet_id: &str,
        req: UpsertMascotaRequest,
        actor: &str,
    ) -> Result<FrontendMascota, ApiError> {
        match self {
            Store::Memory(r) => r.update_pet(company_id, pet_id, req, actor).await,
            Store::Postgres(r) => r.update_pet(company_id, pet_id, req, actor).await,
        }
    }

    pub async fn delete_pet(
        &self,
        company_id: &str,
        pet_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.delete_pet(company_id, pet_id, actor).await,
            Store::Postgres(r) => r.delete_pet(company_id, pet_id, actor).await,
        }
    }

    pub async fn bulk_import_operacion(
        &self,
        company_id: &str,
        req: BulkImportOperacionRequest,
        actor: &str,
    ) -> Result<BulkImportOperacionResult, ApiError> {
        match self {
            Store::Memory(r) => r.bulk_import_operacion(company_id, req, actor).await,
            Store::Postgres(r) => r.bulk_import_operacion(company_id, req, actor).await,
        }
    }

    pub async fn create_mantenimiento(
        &self,
        company_id: &str,
        req: UpsertMantenimientoRequest,
        actor: &str,
    ) -> Result<FrontendMantenimientoPh, ApiError> {
        match self {
            Store::Memory(r) => r.create_mantenimiento(company_id, req, actor).await,
            Store::Postgres(r) => r.create_mantenimiento(company_id, req, actor).await,
        }
    }

    pub async fn update_mantenimiento(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertMantenimientoRequest,
        actor: &str,
    ) -> Result<FrontendMantenimientoPh, ApiError> {
        match self {
            Store::Memory(r) => r.update_mantenimiento(company_id, item_id, req, actor).await,
            Store::Postgres(r) => r.update_mantenimiento(company_id, item_id, req, actor).await,
        }
    }

    pub async fn delete_mantenimiento(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.delete_mantenimiento(company_id, item_id, actor).await,
            Store::Postgres(r) => r.delete_mantenimiento(company_id, item_id, actor).await,
        }
    }

    pub async fn create_reserva(
        &self,
        company_id: &str,
        req: UpsertReservaZonaRequest,
        actor: &str,
    ) -> Result<FrontendReservaZonaPh, ApiError> {
        match self {
            Store::Memory(r) => r.create_reserva(company_id, req, actor).await,
            Store::Postgres(r) => r.create_reserva(company_id, req, actor).await,
        }
    }

    pub async fn update_reserva(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertReservaZonaRequest,
        actor: &str,
    ) -> Result<FrontendReservaZonaPh, ApiError> {
        match self {
            Store::Memory(r) => r.update_reserva(company_id, item_id, req, actor).await,
            Store::Postgres(r) => r.update_reserva(company_id, item_id, req, actor).await,
        }
    }

    pub async fn delete_reserva(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.delete_reserva(company_id, item_id, actor).await,
            Store::Postgres(r) => r.delete_reserva(company_id, item_id, actor).await,
        }
    }

    pub async fn create_pqrs(
        &self,
        company_id: &str,
        req: UpsertPqrsRequest,
        actor: &str,
    ) -> Result<FrontendPqrsPh, ApiError> {
        match self {
            Store::Memory(r) => r.create_pqrs(company_id, req, actor).await,
            Store::Postgres(r) => r.create_pqrs(company_id, req, actor).await,
        }
    }

    pub async fn update_pqrs(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertPqrsRequest,
        actor: &str,
    ) -> Result<FrontendPqrsPh, ApiError> {
        match self {
            Store::Memory(r) => r.update_pqrs(company_id, item_id, req, actor).await,
            Store::Postgres(r) => r.update_pqrs(company_id, item_id, req, actor).await,
        }
    }

    pub async fn delete_pqrs(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.delete_pqrs(company_id, item_id, actor).await,
            Store::Postgres(r) => r.delete_pqrs(company_id, item_id, actor).await,
        }
    }

    pub async fn bulk_import_recaudos(
        &self,
        company_id: &str,
        req: BulkImportRecaudosRequest,
        actor: &str,
    ) -> Result<BulkImportRecaudosResult, ApiError> {
        match self {
            Store::Memory(r) => r.bulk_import_recaudos(company_id, req, actor).await,
            Store::Postgres(r) => r.bulk_import_recaudos(company_id, req, actor).await,
        }
    }

    pub async fn update_unit_cobro(
        &self,
        company_id: &str,
        unit_id: &str,
        req: UpdateUnitCobroRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        match self {
            Store::Memory(r) => r.update_unit_cobro(company_id, unit_id, req, actor).await,
            Store::Postgres(r) => r.update_unit_cobro(company_id, unit_id, req, actor).await,
        }
    }

    pub async fn create_contrato_poliza(
        &self,
        company_id: &str,
        req: UpsertContratoPolizaRequest,
        actor: &str,
    ) -> Result<FrontendContratoPolizaPh, ApiError> {
        match self {
            Store::Memory(r) => r.create_contrato_poliza(company_id, req, actor).await,
            Store::Postgres(r) => r.create_contrato_poliza(company_id, req, actor).await,
        }
    }

    pub async fn update_contrato_poliza(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertContratoPolizaRequest,
        actor: &str,
    ) -> Result<FrontendContratoPolizaPh, ApiError> {
        match self {
            Store::Memory(r) => r.update_contrato_poliza(company_id, item_id, req, actor).await,
            Store::Postgres(r) => r.update_contrato_poliza(company_id, item_id, req, actor).await,
        }
    }

    pub async fn delete_contrato_poliza(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.delete_contrato_poliza(company_id, item_id, actor).await,
            Store::Postgres(r) => r.delete_contrato_poliza(company_id, item_id, actor).await,
        }
    }

    pub async fn create_personal_operativo(
        &self,
        company_id: &str,
        req: UpsertPersonalOperativoRequest,
        actor: &str,
    ) -> Result<FrontendPersonalOperativoPh, ApiError> {
        match self {
            Store::Memory(r) => r.create_personal_operativo(company_id, req, actor).await,
            Store::Postgres(r) => r.create_personal_operativo(company_id, req, actor).await,
        }
    }

    pub async fn update_personal_operativo(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertPersonalOperativoRequest,
        actor: &str,
    ) -> Result<FrontendPersonalOperativoPh, ApiError> {
        match self {
            Store::Memory(r) => r.update_personal_operativo(company_id, item_id, req, actor).await,
            Store::Postgres(r) => r.update_personal_operativo(company_id, item_id, req, actor).await,
        }
    }

    pub async fn delete_personal_operativo(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(r) => r.delete_personal_operativo(company_id, item_id, actor).await,
            Store::Postgres(r) => r.delete_personal_operativo(company_id, item_id, actor).await,
        }
    }

    pub async fn bulk_import_blindaje(
        &self,
        company_id: &str,
        req: BulkImportBlindajeRequest,
        actor: &str,
    ) -> Result<BulkImportBlindajeResult, ApiError> {
        match self {
            Store::Memory(r) => r.bulk_import_blindaje(company_id, req, actor).await,
            Store::Postgres(r) => r.bulk_import_blindaje(company_id, req, actor).await,
        }
    }

    pub async fn list_portal_email_targets(
        &self,
        company_id: &str,
        periodo: Option<&str>,
        solo_con_saldo: bool,
        unit_ids: &[String],
    ) -> Result<(FrontendCopropiedad, String, Vec<PortalEmailTarget>), ApiError> {
        match self {
            Store::Memory(r) => {
                r.list_portal_email_targets(company_id, periodo, solo_con_saldo, unit_ids)
                    .await
            }
            Store::Postgres(r) => {
                r.list_portal_email_targets(company_id, periodo, solo_con_saldo, unit_ids)
                    .await
            }
        }
    }

    pub async fn record_portal_dispatches(
        &self,
        company_id: &str,
        items: Vec<RecordPortalDispatchInput>,
        actor: &str,
    ) -> Result<Vec<PortalEmailDispatchItem>, ApiError> {
        match self {
            Store::Memory(r) => r.record_portal_dispatches(company_id, items, actor).await,
            Store::Postgres(r) => r.record_portal_dispatches(company_id, items, actor).await,
        }
    }

    pub async fn list_portal_dispatches(
        &self,
        company_id: &str,
        periodo: Option<&str>,
    ) -> Result<Vec<PortalEmailDispatchItem>, ApiError> {
        match self {
            Store::Memory(r) => r.list_portal_dispatches(company_id, periodo).await,
            Store::Postgres(r) => r.list_portal_dispatches(company_id, periodo).await,
        }
    }

    pub async fn list_auto_dispatch_companies(
        &self,
        company_id_filter: Option<&str>,
    ) -> Result<Vec<FrontendCopropiedad>, ApiError> {
        match self {
            Store::Memory(r) => r.list_auto_dispatch_companies(company_id_filter).await,
            Store::Postgres(r) => r.list_auto_dispatch_companies(company_id_filter).await,
        }
    }

    pub async fn has_billing_entry_for_period(
        &self,
        company_id: &str,
        periodo: &str,
    ) -> Result<bool, ApiError> {
        match self {
            Store::Memory(r) => r.has_billing_entry_for_period(company_id, periodo).await,
            Store::Postgres(r) => r.has_billing_entry_for_period(company_id, periodo).await,
        }
    }

    pub async fn list_dispatched_unit_ids(
        &self,
        company_id: &str,
        periodo: &str,
        regla: &str,
        canal: &str,
    ) -> Result<std::collections::HashSet<String>, ApiError> {
        match self {
            Store::Memory(r) => {
                r.list_dispatched_unit_ids(company_id, periodo, regla, canal)
                    .await
            }
            Store::Postgres(r) => {
                r.list_dispatched_unit_ids(company_id, periodo, regla, canal)
                    .await
            }
        }
    }

    pub async fn list_entries(
        &self,
        company_id: &str,
        period: Option<&str>,
    ) -> Result<Vec<FrontendComprobante>, ApiError> {
        match self {
            Store::Memory(r) => r.list_entries(company_id, period).await,
            Store::Postgres(r) => r.list_entries(company_id, period).await,
        }
    }

    pub async fn trial_balance(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Value, ApiError> {
        match self {
            Store::Memory(r) => r.trial_balance(company_id, period).await,
            Store::Postgres(r) => r.trial_balance(company_id, period).await,
        }
    }

    pub async fn list_audit(&self, company_id: &str) -> Result<Vec<FrontendAuditoria>, ApiError> {
        match self {
            Store::Memory(r) => r.list_audit(company_id).await,
            Store::Postgres(r) => r.list_audit(company_id).await,
        }
    }

    pub async fn create_audit_note(
        &self,
        company_id: &str,
        req: &AuditNoteRequest,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        match self {
            Store::Memory(r) => r.create_audit_note(company_id, req, actor).await,
            Store::Postgres(r) => r.create_audit_note(company_id, req, actor).await,
        }
    }

    /// Correos de usuarios activos (no superadmin) con alguno de los roles
    /// dados en la copropiedad. Base de las notificaciones de aprobaciones.
    pub async fn company_role_emails(
        &self,
        company_id: &str,
        roles: &[Role],
    ) -> Result<Vec<String>, ApiError> {
        match self {
            Store::Memory(r) => r.company_role_emails(company_id, roles).await,
            Store::Postgres(r) => r.company_role_emails(company_id, roles).await,
        }
    }

    pub async fn create_approval(
        &self,
        company_id: &str,
        req: &ApprovalRequestInput,
        actor: &str,
    ) -> Result<FrontendAprobacion, ApiError> {
        match self {
            Store::Memory(r) => r.create_approval(company_id, req, actor).await,
            Store::Postgres(r) => r.create_approval(company_id, req, actor).await,
        }
    }

    pub async fn list_approvals(
        &self,
        company_id: &str,
    ) -> Result<Vec<FrontendAprobacion>, ApiError> {
        match self {
            Store::Memory(r) => r.list_approvals(company_id).await,
            Store::Postgres(r) => r.list_approvals(company_id).await,
        }
    }

    pub async fn decide_approval(
        &self,
        company_id: &str,
        solicitud_id: &str,
        req: &ApprovalDecisionInput,
        actor: &str,
    ) -> Result<FrontendAprobacion, ApiError> {
        match self {
            Store::Memory(r) => r.decide_approval(company_id, solicitud_id, req, actor).await,
            Store::Postgres(r) => r.decide_approval(company_id, solicitud_id, req, actor).await,
        }
    }

    pub async fn pre_entry_company_id(&self, pre_id: &str) -> Result<Option<String>, ApiError> {
        match self {
            Store::Memory(r) => r.pre_entry_company_id(pre_id).await,
            Store::Postgres(r) => r.pre_entry_company_id(pre_id).await,
        }
    }

    pub async fn entry_company_id(&self, entry_id: &str) -> Result<Option<String>, ApiError> {
        match self {
            Store::Memory(r) => r.entry_company_id(entry_id).await,
            Store::Postgres(r) => r.entry_company_id(entry_id).await,
        }
    }

    pub async fn all_company_ids(&self) -> Result<Vec<String>, ApiError> {
        match self {
            Store::Memory(r) => r.all_company_ids().await,
            Store::Postgres(r) => r.all_company_ids().await,
        }
    }
}

pub fn normalize_requested_companies(requested: Option<&[String]>) -> Option<Vec<String>> {
    let cleaned: Vec<String> = requested?
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

pub fn parse_seed_bundle(seed: &Value) -> Result<(BootstrapDatos, FrontendEstadoApp), ApiError> {
    let datos_val = seed
        .get("datos")
        .cloned()
        .ok_or_else(|| ApiError::Internal("Seed inválido: falta datos".into()))?;
    let estado_val = seed
        .get("estado")
        .cloned()
        .ok_or_else(|| ApiError::Internal("Seed inválido: falta estado".into()))?;
    let datos: BootstrapDatos = serde_json::from_value(datos_val)
        .map_err(|e| ApiError::Internal(format!("Seed datos inválido: {e}")))?;
    let estado: FrontendEstadoApp = serde_json::from_value(estado_val)
        .map_err(|e| ApiError::Internal(format!("Seed estado inválido: {e}")))?;
    Ok((datos, estado))
}

pub fn origin_from_agent(agente: &str) -> String {
    if agente.contains("OCR") {
        "AGENTE_IA_OCR".into()
    } else if agente.contains("DIAN") {
        "AGENTE_IA_DIAN".into()
    } else if agente.contains("CONCILIADOR") {
        "WEBHOOK_NFC".into()
    } else if agente.contains("CIERRE") {
        "CIERRE_AUTOMATICO".into()
    } else {
        "CONTADOR_MANUAL".into()
    }
}

pub fn last_day_of_period(period: &str) -> Result<String, ApiError> {
    let (year, month) = parse_year_month(period)?;
    let (next_y, next_m) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next_first = NaiveDate::from_ymd_opt(next_y, next_m, 1)
        .ok_or_else(|| ApiError::BadRequest(format!("Periodo inválido '{period}'")))?;
    let last = next_first
        .pred_opt()
        .ok_or_else(|| ApiError::BadRequest(format!("Periodo inválido '{period}'")))?;
    Ok(last.format("%Y-%m-%d").to_string())
}

/// Corte de antigüedades: fin del periodo consultado (así dic-2026 en
/// ene-2027 envejece 61 días aunque "hoy" real sea diciembre). Solo el
/// periodo del mes real en curso usa hoy como corte parcial (aún no cierra).
pub fn fecha_corte_periodo(period: &str) -> String {
    let fin = last_day_of_period(period).unwrap_or_else(|_| period.to_string());
    let hoy = Utc::now().format("%Y-%m-%d").to_string();
    if period == hoy.get(..7).unwrap_or("") {
        hoy
    } else {
        fin
    }
}

pub fn next_period_ym(period: &str) -> Result<String, ApiError> {
    let (year, month) = parse_year_month(period)?;
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    Ok(format!("{ny:04}-{nm:02}"))
}

fn parse_year_month(period: &str) -> Result<(i32, u32), ApiError> {
    let parts: Vec<&str> = period.split('-').collect();
    if parts.len() != 2 {
        return Err(ApiError::BadRequest(format!(
            "Periodo inválido '{period}'; usa formato YYYY-MM."
        )));
    }
    let year: i32 = parts[0]
        .parse()
        .map_err(|_| ApiError::BadRequest(format!("Año inválido en periodo '{period}'")))?;
    let month: u32 = parts[1]
        .parse()
        .map_err(|_| ApiError::BadRequest(format!("Mes inválido en periodo '{period}'")))?;
    if !(1..=12).contains(&month) {
        return Err(ApiError::BadRequest(format!("Mes inválido en periodo '{period}'")));
    }
    Ok((year, month))
}

pub fn validate_and_hash_frontend_lines(
    company_id: &str,
    period: &str,
    entry_type: &str,
    date: &str,
    description: &str,
    lineas: &[FrontendLinea],
    puc: &[LedgerAccount],
) -> Result<(Decimal, Decimal, String), ApiError> {
    let draft = ledger::EntryDraft {
        company_id: company_id.to_string(),
        period: period.to_string(),
        entry_type: entry_type.to_string(),
        date: date.to_string(),
        description: description.to_string(),
        lines: ledger::lines_from_frontend(lineas),
    };
    let val = ledger::validate_entry(&draft, puc);
    if !val.ok {
        return Err(ApiError::unprocessable_with(
            val.errors
                .first()
                .cloned()
                .unwrap_or_else(|| "El asiento contable no es válido.".into()),
            serde_json::to_value(&val).unwrap_or(Value::Null),
        ));
    }
    let hash = ledger::entry_hash(&draft);
    Ok((val.total_debit, val.total_credit, hash))
}

pub fn normalize_frontend_lines(lineas: Vec<FrontendLinea>, prefix: &str) -> Vec<FrontendLinea> {
    lineas
        .into_iter()
        .enumerate()
        .map(|(idx, mut l)| {
            if l.id.trim().is_empty() {
                l.id = format!("{prefix}-{}", idx + 1);
            }
            l
        })
        .collect()
}

/// T23: valida un hallazgo de revisión y arma el detalle que queda en la
/// bitácora: `[SEVERIDAD] Título — Detalle (Periodo YYYY-MM)`.
pub fn audit_note_detalle(req: &AuditNoteRequest, periodo_fallback: &str) -> Result<String, ApiError> {
    let titulo = req.titulo.trim();
    let detalle = req.detalle.trim();
    if titulo.len() < 3 || detalle.len() < 5 {
        return Err(ApiError::unprocessable(
            "Escribe un título (mín. 3 caracteres) y un detalle (mín. 5) para el hallazgo.",
        ));
    }
    let severidad = req
        .severidad
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("OBSERVACION")
        .to_uppercase();
    if !matches!(severidad.as_str(), "INFO" | "OBSERVACION" | "HALLAZGO" | "CRITICO") {
        return Err(ApiError::unprocessable(
            "Severidad inválida. Usa INFO, OBSERVACION, HALLAZGO o CRITICO.",
        ));
    }
    let periodo = req
        .periodo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(periodo_fallback);
    Ok(format!("[{severidad}] {titulo} — {detalle} (Periodo {periodo})"))
}

/// T23: tipos de solicitud de aprobación admitidos.
pub const APROBACION_TIPOS: [&str; 4] = ["PRESUPUESTO", "CIERRE", "SALIDAS", "OTRO"];

pub fn validate_approval_input(
    req: &ApprovalRequestInput,
    periodo_fallback: &str,
) -> Result<(String, String, String, Option<String>, String), ApiError> {
    let tipo = req.tipo.trim().to_uppercase();
    if !APROBACION_TIPOS.contains(&tipo.as_str()) {
        return Err(ApiError::unprocessable(
            "Tipo de solicitud inválido. Usa PRESUPUESTO, CIERRE, SALIDAS u OTRO.",
        ));
    }
    let titulo = req.titulo.trim().to_string();
    if titulo.len() < 3 {
        return Err(ApiError::unprocessable(
            "Escribe un título (mín. 3 caracteres) para la solicitud.",
        ));
    }
    let detalle = req
        .detalle
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let referencia = req
        .referencia
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let periodo = req
        .periodo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(periodo_fallback)
        .to_string();
    Ok((tipo, titulo, detalle, referencia, periodo))
}

pub fn normalize_approval_decision(raw: &str) -> Result<String, ApiError> {
    let decision = raw.trim().to_uppercase();
    if decision == "APROBADA" || decision == "RECHAZADA" {
        Ok(decision)
    } else {
        Err(ApiError::unprocessable(
            "Decisión inválida. Usa APROBADA o RECHAZADA.",
        ))
    }
}

pub fn build_reversal_lines(original: &[FrontendLinea], prefix: &str) -> Vec<FrontendLinea> {
    original
        .iter()
        .enumerate()
        .map(|(idx, l)| FrontendLinea {
            id: format!("{prefix}-{}", idx + 1),
            cuenta: l.cuenta.clone(),
            descripcion: format!("Reverso: {}", l.descripcion),
            debito: l.credito,
            credito: l.debito,
            tercero_id: l.tercero_id.clone(),
            unidad_id: l.unidad_id.clone(),
            rubro_id: l.rubro_id.clone(),
        })
        .collect()
}

pub fn compute_cartera_total(
    entries: &[FrontendComprobante],
    unit_ids: &[String],
    company_id: &str,
    period: &str,
) -> Decimal {
    let mut unit_net: HashMap<&str, Decimal> = HashMap::new();
    for c in entries {
        if c.estado != "ASENTADO" || c.empresa_id != company_id || c.periodo.as_str() > period {
            continue;
        }
        for l in &c.lineas {
            let Some(uid) = l.unidad_id.as_deref() else {
                continue;
            };
            if !CARTERA_ACCOUNTS.contains(&l.cuenta.as_str()) {
                continue;
            }
            let acc = unit_net.entry(uid).or_insert(Decimal::ZERO);
            *acc += l.debito - l.credito;
        }
    }
    // Definición única de cartera: suma de saldos positivos por unidad (el
    // saldo a favor de un copropietario no descuenta la de los demás).
    // Suma cruda por unidad y redondeo único al final: concilia al peso con el
    // mayor (no aplicar round_cop por unidad, causaba diferencias de $150).
    let mut total = Decimal::ZERO;
    for uid in unit_ids {
        total += unit_net
            .get(uid.as_str())
            .copied()
            .unwrap_or(Decimal::ZERO)
            .max(Decimal::ZERO);
    }
    ledger::round_cop(total)
}

/// Calcula la cartera vencida (`EN_MORA`) al cierre del periodo dado, igual que
/// `cartera()` en el frontend: unidades no congeladas cuyo saldo más antiguo sin
/// cubrir proviene de un periodo estrictamente anterior a `period`.
pub fn compute_cartera_morosa_from_period_nets(
    unit_period_nets: &[(String, bool, String, Decimal)],
    period: &str,
) -> Decimal {
    let eps = Decimal::new(1, 2); // 0.01
    let mut by_unit: HashMap<&str, (bool, HashMap<&str, Decimal>)> = HashMap::new();
    for (uid, congelada, p, neto) in unit_period_nets {
        if p.as_str() > period {
            continue;
        }
        let entry = by_unit
            .entry(uid.as_str())
            .or_insert_with(|| (*congelada, HashMap::new()));
        if *congelada {
            entry.0 = true;
        }
        *entry.1.entry(p.as_str()).or_insert(Decimal::ZERO) += *neto;
    }

    let mut morosa = Decimal::ZERO;
    for (_uid, (congelada, period_map)) in by_unit {
        if congelada {
            continue;
        }
        let mut periods: Vec<&str> = period_map.keys().copied().collect();
        periods.sort_unstable();

        let mut saldo = Decimal::ZERO;
        let mut periodo_mas_antiguo: Option<&str> = None;
        for p in periods {
            saldo += period_map.get(p).copied().unwrap_or(Decimal::ZERO);
            if saldo <= eps {
                periodo_mas_antiguo = None;
            } else if periodo_mas_antiguo.is_none() {
                periodo_mas_antiguo = Some(p);
            }
        }
        if saldo > eps && periodo_mas_antiguo.is_some_and(|p| p < period) {
            morosa += saldo;
        }
    }
    ledger::round_cop(morosa)
}

pub fn compute_cartera_morosa(
    entries: &[FrontendComprobante],
    units: &[FrontendUnidad],
    company_id: &str,
    period: &str,
) -> Decimal {
    let frozen_by_uid: HashMap<&str, bool> = units
        .iter()
        .filter(|u| u.empresa_id == company_id)
        .map(|u| (u.id.as_str(), u.cartera_congelada))
        .collect();
    let mut rows: Vec<(String, bool, String, Decimal)> = Vec::new();
    for c in entries {
        if c.estado != "ASENTADO" || c.empresa_id != company_id || c.periodo.as_str() > period {
            continue;
        }
        for l in &c.lineas {
            let Some(uid) = l.unidad_id.as_deref() else {
                continue;
            };
            if !CARTERA_ACCOUNTS.contains(&l.cuenta.as_str()) {
                continue;
            }
            let Some(&congelada) = frozen_by_uid.get(uid) else {
                continue;
            };
            rows.push((
                uid.to_string(),
                congelada,
                c.periodo.clone(),
                l.debito - l.credito,
            ));
        }
    }
    compute_cartera_morosa_from_period_nets(&rows, period)
}

/// H1: saldo de PP&E (152405/152805) para decidir la depreciación del cierre.
/// Incluye saldos iniciales parametrizados —la vía de onboarding normal— y
/// todos los movimientos activos (la apertura SÍ cuenta como saldo de PP&E;
/// excluirla solo aplica al traslado del fondo, no al activo).
pub fn compute_ppe_saldo(
    entries: &[FrontendComprobante],
    company: &FrontendCopropiedad,
) -> Decimal {
    let mut total = Decimal::ZERO;
    for code in ["152405", "152805"] {
        if let Some(v) = company.saldos_iniciales.get(code) {
            total += *v;
        }
    }
    for c in entries {
        if c.estado != "ASENTADO" || c.empresa_id != company.id {
            continue;
        }
        for l in &c.lineas {
            if l.cuenta == "152405" || l.cuenta == "152805" {
                total += l.debito - l.credito;
            }
        }
    }
    total
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdadesSaldoOut {
    #[serde(rename = "d0_30")]
    pub d0_30: Decimal,
    #[serde(rename = "d31_60")]
    pub d31_60: Decimal,
    #[serde(rename = "d61_90")]
    pub d61_90: Decimal,
    #[serde(rename = "d90Mas")]
    pub d90_mas: Decimal,
    pub dias_max: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarteraFilaOut {
    pub unidad: FrontendUnidad,
    pub propietario: Option<FrontendTercero>,
    pub arrendatario: Option<FrontendTercero>,
    pub coeficiente: Decimal,
    pub cuota: Decimal,
    pub cargado: Decimal,
    pub pagado: Decimal,
    pub saldo: Decimal,
    pub meses_mora: i64,
    pub dias_vencido: i64,
    pub periodo_mas_antiguo: Option<String>,
    pub estado: String,
    pub edades: EdadesSaldoOut,
}

fn day_number(fecha: &str) -> i64 {
    chrono::NaiveDate::parse_from_str(fecha.trim(), "%Y-%m-%d")
        .map(|d| d.num_days_from_ce() as i64)
        .unwrap_or(0)
}

/// Meses de diferencia entre dos periodos YYYY-MM (réplica de `diasVencido` del motor).
pub fn dias_vencido_periods(desde: &str, hasta: &str) -> i64 {
    let parse = |p: &str| -> (i64, i64) {
        let mut it = p.split('-');
        let y: i64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let m: i64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        (y, m)
    };
    let (y1, m1) = parse(desde);
    let (y2, m2) = parse(hasta);
    (y2 - y1) * 12 + (m2 - m1)
}

/// Réplica de `calcularEdadesFIFO` del motor: abonos a los cargos más viejos primero.
pub fn calcular_edades_fifo(
    cargos: &[(String, Decimal)],
    total_pagado: Decimal,
    fecha_corte: &str,
) -> EdadesSaldoOut {
    let threshold = Decimal::new(1, 2);
    let corte = day_number(fecha_corte);
    let mut ordenados: Vec<&(String, Decimal)> =
        cargos.iter().filter(|(_, m)| *m > threshold).collect();
    ordenados.sort_by(|a, b| a.0.cmp(&b.0));
    let mut por_aplicar = total_pagado.max(Decimal::ZERO);
    let mut out = EdadesSaldoOut {
        d0_30: Decimal::ZERO,
        d31_60: Decimal::ZERO,
        d61_90: Decimal::ZERO,
        d90_mas: Decimal::ZERO,
        dias_max: 0,
    };
    for (fecha, monto) in ordenados {
        let mut pendiente = *monto;
        if por_aplicar > threshold {
            let cubierto = pendiente.min(por_aplicar);
            pendiente -= cubierto;
            por_aplicar -= cubierto;
        }
        if pendiente <= threshold {
            continue;
        }
        let dias = (corte - day_number(fecha)).max(0);
        if dias > out.dias_max {
            out.dias_max = dias;
        }
        if dias <= 30 {
            out.d0_30 += pendiente;
        } else if dias <= 60 {
            out.d31_60 += pendiente;
        } else if dias <= 90 {
            out.d61_90 += pendiente;
        } else {
            out.d90_mas += pendiente;
        }
    }
    out
}

/// Réplica server-side de `cartera()` del motor (misma semántica FIFO/estados).
pub fn compute_cartera_rows(
    entries: &[FrontendComprobante],
    company: &FrontendCopropiedad,
    units: &[FrontendUnidad],
    terceros: &[FrontendTercero],
    period: &str,
) -> Vec<CarteraFilaOut> {
    let threshold = Decimal::new(1, 2);
    let fecha_corte = fecha_corte_periodo(period);
    let mut periodos: Vec<String> = Vec::new();
    for c in entries {
        if c.estado == "ASENTADO"
            && c.empresa_id == company.id
            && c.periodo.as_str() <= period
            && !periodos.contains(&c.periodo)
        {
            periodos.push(c.periodo.clone());
        }
    }
    periodos.sort();

    units
        .iter()
        .map(|unidad| {
            let mut cargado = Decimal::ZERO;
            let mut pagado = Decimal::ZERO;
            let mut saldo_por_periodo = Decimal::ZERO;
            let mut periodo_mas_antiguo: Option<String> = None;
            let mut meses_mora: i64 = 0;
            let mut cargos_unit: Vec<(String, Decimal)> = Vec::new();

            for p in &periodos {
                let mut cargo = Decimal::ZERO;
                let mut abono = Decimal::ZERO;
                for c in entries {
                    if c.estado != "ASENTADO" || c.empresa_id != company.id || &c.periodo != p {
                        continue;
                    }
                    for l in &c.lineas {
                        if l.unidad_id.as_deref() != Some(unidad.id.as_str()) {
                            continue;
                        }
                        if !CARTERA_ACCOUNTS.contains(&l.cuenta.as_str()) {
                            continue;
                        }
                        cargo += l.debito;
                        abono += l.credito;
                        if l.debito > Decimal::ZERO {
                            cargos_unit.push((c.fecha.clone(), l.debito));
                        }
                    }
                }
                cargado += cargo;
                pagado += abono;
                saldo_por_periodo += cargo - abono;
                if saldo_por_periodo <= threshold {
                    periodo_mas_antiguo = None;
                    meses_mora = 0;
                } else if periodo_mas_antiguo.is_none() {
                    periodo_mas_antiguo = Some(p.clone());
                    meses_mora = dias_vencido_periods(p, period);
                }
            }

            let saldo = cargado - pagado;
            if saldo <= threshold {
                periodo_mas_antiguo = None;
                meses_mora = 0;
            }
            let edades = if saldo > threshold {
                calcular_edades_fifo(&cargos_unit, pagado.max(Decimal::ZERO), &fecha_corte)
            } else {
                EdadesSaldoOut {
                    d0_30: Decimal::ZERO,
                    d31_60: Decimal::ZERO,
                    d61_90: Decimal::ZERO,
                    d90_mas: Decimal::ZERO,
                    dias_max: 0,
                }
            };
            let estado = if saldo <= threshold {
                "AL_DIA"
            } else if unidad.cartera_congelada {
                "CONGELADA"
            } else if periodo_mas_antiguo
                .as_deref()
                .is_some_and(|p| p < period)
            {
                "EN_MORA"
            } else {
                "POR_VENCER"
            };
            let cuota = ledger::round_cop(
                (company.presupuesto_anual / Decimal::from(12)) * unidad.coeficiente
                    / Decimal::from(100),
            );
            CarteraFilaOut {
                propietario: terceros.iter().find(|t| t.id == unidad.propietario_id).cloned(),
                arrendatario: unidad
                    .arrendatario_id
                    .as_ref()
                    .and_then(|aid| terceros.iter().find(|t| &t.id == aid))
                    .cloned(),
                unidad: unidad.clone(),
                coeficiente: unidad.coeficiente,
                cuota,
                cargado,
                pagado,
                saldo,
                meses_mora,
                dias_vencido: if saldo > threshold { edades.dias_max } else { 0 },
                periodo_mas_antiguo,
                estado: estado.to_string(),
                edades,
            }
        })
        .collect()
}

/// Saldo de un conjunto de cuentas (réplica de `saldoCuentas` del motor):
/// saldos iniciales parametrizados + movimientos activos hasta el corte.
pub fn saldo_cuentas_backend(
    entries: &[FrontendComprobante],
    company: &FrontendCopropiedad,
    cuentas: &[&str],
    naturaleza_credito: bool,
    periodo: Option<&str>,
) -> Decimal {
    let mut total = Decimal::ZERO;
    for code in cuentas {
        if let Some(v) = company.saldos_iniciales.get(*code) {
            total += *v;
        }
    }
    for c in entries {
        if c.estado != "ASENTADO" || c.empresa_id != company.id {
            continue;
        }
        if let Some(p) = periodo {
            if c.periodo.as_str() > p {
                continue;
            }
        }
        for l in &c.lineas {
            if !cuentas.contains(&l.cuenta.as_str()) {
                continue;
            }
            total += if naturaleza_credito {
                l.credito - l.debito
            } else {
                l.debito - l.credito
            };
        }
    }
    total
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProveedorFilaOut {
    pub tercero_id: String,
    pub nombre: String,
    pub documento: String,
    pub facturado: Decimal,
    pub pagado: Decimal,
    pub saldo: Decimal,
    pub edades: EdadesSaldoOut,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CesOut {
    pub id: String,
    pub consecutivo: i64,
    pub fecha: String,
    pub referencia: Option<String>,
    pub total_debito: Decimal,
    pub tercero_id: Option<String>,
}

/// Réplica de `cuentasPorPagar` del motor (220505 por proveedor, FIFO).
pub fn compute_cuentas_por_pagar(
    entries: &[FrontendComprobante],
    company_id: &str,
    terceros: &[FrontendTercero],
    period: &str,
) -> Vec<ProveedorFilaOut> {
    let threshold = Decimal::new(1, 2);
    let fecha_corte = fecha_corte_periodo(period);
    struct Acc {
        nombre: String,
        documento: String,
        facturado: Decimal,
        pagado: Decimal,
        facturas: Vec<(String, Decimal)>,
    }
    let mut map: std::collections::HashMap<String, Acc> = std::collections::HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for c in entries {
        if c.estado != "ASENTADO" || c.empresa_id != company_id || c.periodo.as_str() > period {
            continue;
        }
        for l in &c.lineas {
            if l.cuenta != "220505" {
                continue;
            }
            let tid = l
                .tercero_id
                .clone()
                .unwrap_or_else(|| "__sin_tercero__".to_string());
            if !map.contains_key(&tid) {
                let tp = terceros.iter().find(|t| t.id == tid);
                order.push(tid.clone());
                map.insert(
                    tid.clone(),
                    Acc {
                        nombre: tp
                            .map(|t| t.nombre.clone())
                            .unwrap_or_else(|| "Proveedor sin asignar".into()),
                        documento: tp.map(|t| t.documento.clone()).unwrap_or_else(|| "—".into()),
                        facturado: Decimal::ZERO,
                        pagado: Decimal::ZERO,
                        facturas: Vec::new(),
                    },
                );
            }
            let cur = map.get_mut(&tid).expect("recién insertado");
            cur.facturado += l.credito;
            cur.pagado += l.debito;
            if l.credito > Decimal::ZERO {
                cur.facturas.push((c.fecha.clone(), l.credito));
            }
        }
    }
    let mut out: Vec<ProveedorFilaOut> = order
        .iter()
        .map(|tid| {
            let x = &map[tid];
            let saldo = ledger::round_cop(x.facturado - x.pagado);
            let edades = if saldo > threshold {
                calcular_edades_fifo(&x.facturas, x.pagado.max(Decimal::ZERO), &fecha_corte)
            } else {
                EdadesSaldoOut {
                    d0_30: Decimal::ZERO,
                    d31_60: Decimal::ZERO,
                    d61_90: Decimal::ZERO,
                    d90_mas: Decimal::ZERO,
                    dias_max: 0,
                }
            };
            ProveedorFilaOut {
                tercero_id: tid.clone(),
                nombre: x.nombre.clone(),
                documento: x.documento.clone(),
                facturado: ledger::round_cop(x.facturado),
                pagado: ledger::round_cop(x.pagado),
                saldo,
                edades,
            }
        })
        .collect();
    out.sort_by(|a, b| b.saldo.cmp(&a.saldo));
    out
}

/// Anti-doble-dispersión: quita los CE que ya están en una orden GENERADA
/// (pendiente de acuse) o PROCESADA. Una orden RECHAZADA libera sus CE para
/// volver a dispersarlos. Devuelve (ces_filtrados, excluidos).
pub fn filtrar_ces_ya_dispersados(
    ces: Vec<CesOut>,
    refs_en_ordenes_vivas: &std::collections::HashSet<String>,
) -> (Vec<CesOut>, usize) {
    let antes = ces.len();
    let filtrados: Vec<CesOut> = ces
        .into_iter()
        .filter(|ce| !refs_en_ordenes_vivas.contains(&format!("CE-{}", ce.consecutivo)))
        .collect();
    let excluidos = antes - filtrados.len();
    (filtrados, excluidos)
}

/// CE del periodo para el archivo de dispersión (tercero del débito CxP).
/// Incluye PROGRAMADO (aún sin ejecutar: es lo que va al banco) y ASENTADO
/// (flujo heredado de un solo paso); excluye ANULADO.
pub fn compute_ces_dispersion(
    entries: &[FrontendComprobante],
    company_id: &str,
    period: &str,
) -> Vec<CesOut> {
    let mut out: Vec<CesOut> = Vec::new();
    for c in entries {
        if !(c.estado == "ASENTADO" || c.estado == "PROGRAMADO")
            || c.empresa_id != company_id
            || c.tipo != "CE"
            || c.periodo != period
        {
            continue;
        }
        let tercero_id = c
            .lineas
            .iter()
            .find(|l| l.debito > Decimal::ZERO && l.tercero_id.is_some())
            .and_then(|l| l.tercero_id.clone());
        out.push(CesOut {
            id: c.id.clone(),
            consecutivo: c.consecutivo,
            fecha: c.fecha.clone(),
            referencia: c.referencia.clone(),
            total_debito: c.total_debito,
            tercero_id,
        });
    }
    out.sort_by(|a, b| a.consecutivo.cmp(&b.consecutivo));
    out
}

/// Referencia de recaudo estilo convenio: NIT (sin DV) + código de unidad sin
/// guiones (ej. `9014823194T1101`). La misma que ve el residente en el portal
/// y que el matcher de extracto reconoce.
pub fn referencia_recaudo(nit: &str, codigo_unidad: &str) -> String {
    // El NIT puede traer dígito de verificación tras '-': se conserva el cuerpo.
    let cuerpo_raw = nit.split('-').next().unwrap_or(nit);
    let cuerpo: String = cuerpo_raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let cod: String = codigo_unidad
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase();
    format!("{cuerpo}{cod}")
}

/// Construye los renglones de dispersión desde los CE del periodo: solo los
/// beneficiarios con banco y cuenta cargados entran; el resto se cuenta como omitido.
pub fn dispersion_desde_ces(
    ces: &[CesOut],
    terceros: &HashMap<String, &FrontendTercero>,
) -> (Vec<crate::domain::DispersionRenglonOut>, usize) {
    let mut out = Vec::new();
    let mut omitidos = 0usize;
    for ce in ces {
        let ter = ce
            .tercero_id
            .as_deref()
            .and_then(|tid| terceros.get(tid).copied());
        let Some(ter) = ter else {
            omitidos += 1;
            continue;
        };
        if ter.banco.trim().is_empty() || ter.cuenta_bancaria.trim().is_empty() {
            omitidos += 1;
            continue;
        }
        let comprobante = format!("CE-{}", ce.consecutivo);
        out.push(crate::domain::DispersionRenglonOut {
            id: String::new(),
            orden_id: String::new(),
            fecha: ce.fecha.clone(),
            comprobante_ref: comprobante.clone(),
            beneficiario: ter.nombre.clone(),
            documento: ter.documento.clone(),
            banco: ter.banco.clone(),
            tipo_cuenta: ter.tipo_cuenta.clone(),
            cuenta: ter.cuenta_bancaria.clone(),
            valor: ledger::round_cop(ce.total_debito),
            referencia: ce
                .referencia
                .clone()
                .filter(|r| !r.trim().is_empty())
                .unwrap_or(comprobante),
            estado: "PENDIENTE".into(),
        });
    }
    (out, omitidos)
}

/// CSV plano de dispersión (mismo formato que el generador del frontend).
pub fn dispersion_csv(renglones: &[crate::domain::DispersionRenglonOut]) -> String {
    let esc = |v: &str| format!("\"{}\"", v.replace('"', "\"\""));
    let mut lines = vec![
        "fecha,comprobante,beneficiario,documento,banco,tipo_cuenta,cuenta,valor,referencia"
            .to_string(),
    ];
    for r in renglones {
        let fila: Vec<String> = [
            r.fecha.clone(),
            r.comprobante_ref.clone(),
            r.beneficiario.clone(),
            r.documento.clone(),
            r.banco.clone(),
            r.tipo_cuenta.clone(),
            r.cuenta.clone(),
            ledger::round_cop(r.valor).to_string(),
            r.referencia.clone(),
        ]
        .iter()
        .map(|v| esc(v))
        .collect();
        lines.push(fila.join(","));
    }
    format!("\u{FEFF}{}", lines.join("\r\n"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EjecucionFilaOut {
    pub rubro: FrontendRubro,
    pub presupuesto_anual: Decimal,
    pub presupuesto: Decimal,
    pub ejecutado: Decimal,
    pub disponible: Decimal,
    pub pct: Decimal,
    pub esperado_pct: Decimal,
    pub estado: String,
}

/// Réplica de `ejecucionPresupuestal` del motor (anual/acumulado/mensual).
pub fn compute_ejecucion(
    entries: &[FrontendComprobante],
    pre_asientos: &[FrontendPreAsiento],
    company: &FrontendCopropiedad,
    rubros: &[FrontendRubro],
    accounts: &[LedgerAccount],
    period: &str,
    alcance: &str,
) -> Vec<EjecucionFilaOut> {
    let puc: std::collections::HashMap<&str, &LedgerAccount> =
        accounts.iter().map(|a| (a.code.as_str(), a)).collect();
    let anio = period.split('-').next().unwrap_or("");
    let mes: i64 = period
        .split('-')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
        .clamp(1, 12);
    let esperado_pct: Decimal = if alcance == "anual" {
        Decimal::from(mes) * Decimal::from(100) / Decimal::from(12)
    } else {
        Decimal::from(100)
    };

    let en_periodo = |p: &str| -> bool {
        if alcance == "mensual" {
            p == period
        } else {
            p.starts_with(anio) && p <= period
        }
    };
    let aplica = |l: &FrontendLinea,
                  header_rubro_id: &Option<String>,
                  rubro: &FrontendRubro|
     -> bool {
        let Some(cuenta) = puc.get(l.cuenta.as_str()) else {
            return false;
        };
        if cuenta.account_type != "GASTO" {
            return false;
        }
        if let Some(rid) = l.rubro_id.as_ref().or(header_rubro_id.as_ref()) {
            return rid == &rubro.id;
        }
        if let Some(rk) = &cuenta.rubric_key {
            return rubros.iter().any(|r| &r.key == rk) && rk == &rubro.key;
        }
        let candidatos: Vec<&FrontendRubro> =
            rubros.iter().filter(|r| r.cuenta == l.cuenta).collect();
        if candidatos.len() == 1 {
            return candidatos[0].id == rubro.id;
        }
        if candidatos.len() > 1 {
            let por_prov = l.tercero_id.as_ref().and_then(|tid| {
                candidatos
                    .iter()
                    .find(|r| r.proveedor_id.as_deref() == Some(tid.as_str()))
            });
            return por_prov.copied().unwrap_or(candidatos[0]).id == rubro.id;
        }
        false
    };

    let mut out: Vec<EjecucionFilaOut> = Vec::new();
    for rubro in rubros {
        let mut ejecutado = Decimal::ZERO;
        for c in entries {
            if c.estado != "ASENTADO" || c.empresa_id != company.id || !en_periodo(&c.periodo) {
                continue;
            }
            for l in &c.lineas {
                if aplica(l, &None, rubro) {
                    ejecutado += l.debito - l.credito;
                }
            }
        }
        // Facturas radicadas en Bandeja aún por contabilizar (pre-asientos
        // PENDIENTE): alimentan la ejecución Presupuesto ↔ Compras. APROBADO
        // ya está como comprobante (no duplicar); RECHAZADO no cuenta.
        for p in pre_asientos {
            if p.empresa_id != company.id || p.estado != "PENDIENTE" || !en_periodo(&p.periodo) {
                continue;
            }
            for l in &p.lineas {
                if aplica(l, &p.rubro_id, rubro) {
                    ejecutado += l.debito - l.credito;
                }
            }
        }
        let presupuesto = if alcance == "mensual" {
            ledger::round_cop(rubro.presupuesto_anual / Decimal::from(12))
        } else if alcance == "acumulado" && mes >= 12 {
            // QA #7: a diciembre el acumulado es el anual exacto, sin perder
            // el residuo al redondear a centenas cada rubro.
            rubro.presupuesto_anual
        } else if alcance == "acumulado" {
            ledger::round_cop(rubro.presupuesto_anual / Decimal::from(12) * Decimal::from(mes))
        } else {
            rubro.presupuesto_anual
        };
        let pct = if presupuesto > Decimal::ZERO {
            (ejecutado / presupuesto * Decimal::from(100) * Decimal::from(10)).round_dp(0)
                / Decimal::from(10)
        } else {
            Decimal::ZERO
        };
        let estado = if alcance == "anual" {
            if pct >= Decimal::from(100) {
                "critico"
            } else if pct >= Decimal::from(90) || pct > esperado_pct + Decimal::from(15) {
                "alerta"
            } else {
                "normal"
            }
        } else if pct > Decimal::from(100) {
            "critico"
        } else if pct >= Decimal::from(90) {
            "alerta"
        } else {
            "normal"
        };
        out.push(EjecucionFilaOut {
            rubro: rubro.clone(),
            presupuesto_anual: rubro.presupuesto_anual,
            presupuesto,
            ejecutado: ledger::round_cop(ejecutado),
            disponible: ledger::round_cop(presupuesto - ejecutado),
            pct,
            esperado_pct,
            estado: estado.to_string(),
        });
    }
    out.sort_by(|a, b| b.pct.cmp(&a.pct));
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumenPeriodoOut {
    pub facturado: Decimal,
    pub recaudado: Decimal,
    pub descuentos: Decimal,
    pub gastos: Decimal,
    pub causado: Decimal,
    pub cartera: Decimal,
    pub unidades_al_dia: i64,
    pub unidades_en_mora: i64,
}

/// Réplica de `resumenPeriodo` del motor (sobre filas de cartera ya calculadas).
pub fn compute_resumen_periodo(
    entries: &[FrontendComprobante],
    company: &FrontendCopropiedad,
    accounts: &[LedgerAccount],
    period: &str,
    cartera_rows: &[CarteraFilaOut],
) -> ResumenPeriodoOut {
    let gasto_codes: std::collections::HashSet<&str> = accounts
        .iter()
        .filter(|a| a.account_type == "GASTO")
        .map(|a| a.code.as_str())
        .collect();
    let (mut facturado, mut recaudado, mut descuentos, mut gastos) = (
        Decimal::ZERO,
        Decimal::ZERO,
        Decimal::ZERO,
        Decimal::ZERO,
    );
    for c in entries {
        if c.estado != "ASENTADO" || c.empresa_id != company.id || c.periodo != period {
            continue;
        }
        if es_apertura_referencia(c.referencia.as_deref()) {
            continue;
        }
        for l in &c.lineas {
            if (l.cuenta == "417005" || l.cuenta == "281510") && l.credito > Decimal::ZERO {
                facturado += l.credito;
            }
            if c.tipo == "RC" && l.cuenta == "111005" && l.debito > Decimal::ZERO {
                recaudado += l.debito;
            }
            if l.cuenta == "417035" && l.debito > Decimal::ZERO {
                descuentos += l.debito;
            }
            if gasto_codes.contains(l.cuenta.as_str()) && l.debito > Decimal::ZERO {
                gastos += l.debito;
            }
        }
    }
    let threshold = Decimal::new(1, 2);
    ResumenPeriodoOut {
        facturado: ledger::round_cop(facturado),
        recaudado: ledger::round_cop(recaudado),
        descuentos: ledger::round_cop(descuentos),
        gastos: ledger::round_cop(gastos),
        causado: ledger::round_cop(gastos),
        cartera: ledger::round_cop(
            cartera_rows.iter().map(|r| r.saldo).sum::<Decimal>(),
        ),
        unidades_al_dia: cartera_rows.iter().filter(|r| r.saldo <= threshold).count() as i64,
        unidades_en_mora: cartera_rows.iter().filter(|r| r.saldo > threshold).count() as i64,
    }
}

pub fn es_apertura_referencia(referencia: Option<&str>) -> bool {
    referencia
        .unwrap_or("")
        .trim()
        .to_uppercase()
        .starts_with("APERTURA")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopMorosoOut {
    pub unidad_id: String,
    pub etiqueta: String,
    pub torre: String,
    pub numero: String,
    pub propietario: String,
    pub saldo: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopProveedorOut {
    pub tercero_id: String,
    pub nombre: String,
    pub documento: String,
    pub saldo: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumenOperativoOut {
    pub cartera_total: Decimal,
    pub cartera_vencida: Decimal,
    pub unidades_al_dia: i64,
    pub unidades_en_mora: i64,
    pub bancos_disponible: Decimal,
    pub fondo_imprevistos: Decimal,
    pub cxp_total: Decimal,
    pub cxp_proveedores: i64,
    pub ejecucion_presupuesto: Decimal,
    pub ejecucion_ejecutado: Decimal,
    pub ejecucion_pct: Decimal,
    pub top_morosos: Vec<TopMorosoOut>,
    pub top_proveedores: Vec<TopProveedorOut>,
}

/// KPIs operativos del Inicio (réplica de los cálculos del dashboard).
pub fn compute_resumen_operativo(
    entries: &[FrontendComprobante],
    pre_asientos: &[FrontendPreAsiento],
    company: &FrontendCopropiedad,
    units: &[FrontendUnidad],
    terceros: &[FrontendTercero],
    rubros: &[FrontendRubro],
    accounts: &[LedgerAccount],
    period: &str,
) -> ResumenOperativoOut {
    let rows = compute_cartera_rows(entries, company, units, terceros, period);
    let cartera_total: Decimal = rows.iter().map(|r| r.saldo.max(Decimal::ZERO)).sum();
    let cartera_vencida: Decimal = rows
        .iter()
        .filter(|r| r.estado == "EN_MORA")
        .map(|r| r.saldo.max(Decimal::ZERO))
        .sum();
    let mut top_morosos: Vec<TopMorosoOut> = rows
        .iter()
        .filter(|r| r.saldo > Decimal::ZERO)
        .map(|r| TopMorosoOut {
            unidad_id: r.unidad.id.clone(),
            etiqueta: format!("{} {}", r.unidad.torre, r.unidad.numero),
            torre: r.unidad.torre.clone(),
            numero: r.unidad.numero.clone(),
            propietario: r
                .propietario
                .as_ref()
                .map(|t| t.nombre.clone())
                .unwrap_or_default(),
            saldo: r.saldo,
        })
        .collect();
    top_morosos.sort_by(|a, b| b.saldo.cmp(&a.saldo));
    top_morosos.truncate(5);

    let cxp = compute_cuentas_por_pagar(entries, &company.id, terceros, period);
    let cxp_total: Decimal = cxp.iter().map(|p| p.saldo.max(Decimal::ZERO)).sum();
    let cxp_proveedores = cxp.iter().filter(|p| p.saldo > Decimal::ZERO).count() as i64;
    let top_proveedores: Vec<TopProveedorOut> = cxp
        .iter()
        .filter(|p| p.saldo > Decimal::ZERO)
        .take(5)
        .map(|p| TopProveedorOut {
            tercero_id: p.tercero_id.clone(),
            nombre: p.nombre.clone(),
            documento: p.documento.clone(),
            saldo: p.saldo,
        })
        .collect();

    let bancos_disponible = saldo_cuentas_backend(
        entries,
        company,
        &["111005", "110505"],
        false,
        None,
    );
    let fondo_imprevistos = saldo_cuentas_backend(
        entries,
        company,
        &["281510", "281005"],
        true,
        Some(period),
    );

    let ejec = compute_ejecucion(entries, pre_asientos, company, rubros, accounts, period, "anual");
    let ejecucion_presupuesto: Decimal = ejec.iter().map(|f| f.presupuesto).sum();
    let ejecucion_ejecutado: Decimal = ejec.iter().map(|f| f.ejecutado).sum();
    let ejecucion_pct = if ejecucion_presupuesto > Decimal::ZERO {
        (ejecucion_ejecutado / ejecucion_presupuesto * Decimal::from(100))
            .round_dp(0)
    } else {
        Decimal::ZERO
    };

    ResumenOperativoOut {
        cartera_total,
        cartera_vencida,
        unidades_al_dia: rows.iter().filter(|r| r.estado == "AL_DIA").count() as i64,
        unidades_en_mora: rows.iter().filter(|r| r.estado == "EN_MORA").count() as i64,
        bancos_disponible,
        fondo_imprevistos,
        cxp_total,
        cxp_proveedores,
        ejecucion_presupuesto,
        ejecucion_ejecutado,
        ejecucion_pct,
        top_morosos,
        top_proveedores,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProveedoresReportOut {
    pub proveedores: Vec<ProveedorFilaOut>,
    pub ces: Vec<CesOut>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EjecucionReportOut {
    pub filas: Vec<EjecucionFilaOut>,
    pub resumen: ResumenPeriodoOut,
}

/// Anticipos de copropietarios por unidad (280505 con unidad_id, neto crédito
/// de periodos anteriores): es el dinero prepaid que la causación debe aplicar
/// contra la cuota en vez de dejarlo sembrado en el pasivo para siempre.
pub fn compute_unit_anticipos(
    entries: &[FrontendComprobante],
    company_id: &str,
    before_period: &str,
) -> HashMap<String, Decimal> {
    let mut unit_net: HashMap<String, Decimal> = HashMap::new();
    for c in entries {
        if c.estado != "ASENTADO"
            || c.empresa_id != company_id
            || c.periodo.as_str() >= before_period
        {
            continue;
        }
        for l in &c.lineas {
            if l.cuenta != "280505" {
                continue;
            }
            let Some(uid) = l.unidad_id.as_ref() else {
                continue;
            };
            let acc = unit_net.entry(uid.clone()).or_insert(Decimal::ZERO);
            *acc += l.credito - l.debito;
        }
    }
    unit_net
        .into_iter()
        .map(|(uid, raw)| (uid, ledger::round_cop(raw)))
        .filter(|(_, bal)| *bal > Decimal::ZERO)
        .collect()
}

/// Base de la mora: saldo de CAPITAL vencido (130505 ordinarias + 130510
/// extraordinarias) de periodos anteriores. Excluye 130515 (intereses ya
/// causados) y 130520 (multas): la mora es simple, sin capitalizar.
pub fn compute_unit_overdue_balances(
    entries: &[FrontendComprobante],
    company_id: &str,
    before_period: &str,
) -> HashMap<String, Decimal> {
    let mut unit_net: HashMap<String, Decimal> = HashMap::new();
    for c in entries {
        if c.estado != "ASENTADO"
            || c.empresa_id != company_id
            || c.periodo.as_str() >= before_period
        {
            continue;
        }
        for l in &c.lineas {
            let Some(uid) = l.unidad_id.as_ref() else {
                continue;
            };
            if !matches!(l.cuenta.as_str(), "130505" | "130510") {
                continue;
            }
            let acc = unit_net.entry(uid.clone()).or_insert(Decimal::ZERO);
            *acc += l.debito - l.credito;
        }
    }
    unit_net
        .into_iter()
        .map(|(uid, raw)| (uid, ledger::round_cop(raw)))
        .filter(|(_, bal)| *bal > Decimal::ZERO)
        .collect()
}

pub fn build_billing_lines(
    company: &FrontendCopropiedad,
    units: &[FrontendUnidad],
    overdue_balances: &HashMap<String, Decimal>,
    anticipos: &HashMap<String, Decimal>,
    incluir_mora: bool,
) -> Result<(Vec<FrontendLinea>, usize), ApiError> {
    if units.is_empty() {
        return Err(ApiError::unprocessable(
            "La copropiedad no tiene unidades inmobiliarias registradas.",
        ));
    }
    let hundred = Decimal::from(100);
    let twelve = Decimal::from(12);
    let cuota_global = company.presupuesto_anual / twelve;
    let modo = company.modo_liquidacion.trim().to_ascii_uppercase();
    if modo == "CUOTA_FIJA" && company.cuota_fija_mensual <= Decimal::ZERO {
        return Err(ApiError::unprocessable(
            "Configura el valor de la cuota fija mensual en Configuración del conjunto.",
        ));
    }

    let mut lines = Vec::new();
    let mut total_expensas = Decimal::ZERO;
    let mut billed_units = 0usize;

    for u in units {
        let cuota = match modo.as_str() {
            "CUOTA_FIJA" => ledger::round_cop(company.cuota_fija_mensual),
            "CUOTA_POR_UNIDAD" => {
                let base = if u.cuota_fija_mensual > Decimal::ZERO {
                    u.cuota_fija_mensual
                } else {
                    company.cuota_fija_mensual
                };
                ledger::round_cop(base)
            }
            _ => ledger::round_cop(cuota_global * u.coeficiente / hundred),
        };
        if cuota <= Decimal::ZERO {
            continue;
        }
        let pagador_id = u
            .arrendatario_id
            .clone()
            .unwrap_or_else(|| u.propietario_id.clone());
        lines.push(FrontendLinea {
            id: String::new(),
            cuenta: "130505".into(),
            descripcion: format!("Expensa ordinaria {} {}", u.torre, u.numero),
            debito: cuota,
            credito: Decimal::ZERO,
            tercero_id: Some(pagador_id.clone()),
            unidad_id: Some(u.id.clone()),
            rubro_id: None,
        });
        // Aplicación de anticipo (280505) contra esta cuota: el ingreso ya se
        // reconoce en la causación total; aquí solo se consume el pasivo del
        // anticipo y se descuenta de la CxC de la unidad (neto cero en 130505).
        let anticipo_disp = anticipos
            .get(&u.id)
            .copied()
            .unwrap_or(Decimal::ZERO)
            .min(cuota);
        if anticipo_disp > Decimal::ZERO {
            lines.push(FrontendLinea {
                id: String::new(),
                cuenta: "280505".into(),
                descripcion: format!("Aplicación de anticipo a cuota {} {}", u.torre, u.numero),
                debito: anticipo_disp,
                credito: Decimal::ZERO,
                tercero_id: Some(pagador_id.clone()),
                unidad_id: Some(u.id.clone()),
                rubro_id: None,
            });
            lines.push(FrontendLinea {
                id: String::new(),
                cuenta: "130505".into(),
                descripcion: format!("Aplicación de anticipo a cuota {} {}", u.torre, u.numero),
                debito: Decimal::ZERO,
                credito: anticipo_disp,
                tercero_id: Some(pagador_id.clone()),
                unidad_id: Some(u.id.clone()),
                rubro_id: None,
            });
        }
        total_expensas += cuota;
        billed_units += 1;
    }

    if total_expensas <= Decimal::ZERO {
        return Err(ApiError::unprocessable(match modo.as_str() {
            "CUOTA_FIJA" => "El valor de la cuota fija mensual debe ser mayor a cero.",
            "CUOTA_POR_UNIDAD" => "Asigna una cuota fija mensual a las unidades (o una cuota base) antes de facturar.",
            _ => "El valor calculado de expensas es cero; revisa el presupuesto anual y coeficientes.",
        }));
    }

    let fondo = ledger::round_cop(total_expensas * company.fondo_imprevistos_pct / hundred);
    let ingreso_ordinario = total_expensas - fondo;

    if ingreso_ordinario > Decimal::ZERO {
        lines.push(FrontendLinea {
            id: String::new(),
            cuenta: "417005".into(),
            descripcion: "Causación expensas ordinarias del mes".into(),
            debito: Decimal::ZERO,
            credito: ingreso_ordinario,
            tercero_id: None,
            unidad_id: None,
            rubro_id: None,
        });
    }
    if fondo > Decimal::ZERO {
        lines.push(FrontendLinea {
            id: String::new(),
            cuenta: "281510".into(),
            descripcion: "Apropiación fondo de imprevistos Ley 675".into(),
            debito: Decimal::ZERO,
            credito: fondo,
            tercero_id: None,
            unidad_id: None,
            rubro_id: None,
        });
    }

    if incluir_mora && company.tasa_mora_mensual > Decimal::ZERO {
        let mut total_mora = Decimal::ZERO;
        for u in units {
            if u.cartera_congelada {
                continue;
            }
            let Some(&saldo) = overdue_balances.get(&u.id) else {
                continue;
            };
            let mora = ledger::round_cop(saldo * company.tasa_mora_mensual / hundred);
            if mora <= Decimal::ZERO {
                continue;
            }
            let pagador_id = u
                .arrendatario_id
                .clone()
                .unwrap_or_else(|| u.propietario_id.clone());
            lines.push(FrontendLinea {
                id: String::new(),
                cuenta: "130515".into(),
                descripcion: format!("Interés de mora {} {}", u.torre, u.numero),
                debito: mora,
                credito: Decimal::ZERO,
                tercero_id: Some(pagador_id),
                unidad_id: Some(u.id.clone()),
                rubro_id: None,
            });
            total_mora += mora;
        }
        if total_mora > Decimal::ZERO {
            lines.push(FrontendLinea {
                id: String::new(),
                cuenta: "417030".into(),
                descripcion: "Intereses de mora sobre cartera vencida".into(),
                debito: Decimal::ZERO,
                credito: total_mora,
                tercero_id: None,
                unidad_id: None,
                rubro_id: None,
            });
        }
    }

    Ok((lines, billed_units))
}

pub fn compute_traslado_fondo(
    entries: &[FrontendComprobante],
    company_id: &str,
    period: &str,
) -> Decimal {
    let mut raw = Decimal::ZERO;
    for c in entries {
        if c.estado != "ASENTADO" || c.empresa_id != company_id || c.periodo != period {
            continue;
        }
        // T09: el asiento de apertura trae saldos iniciales; no es un traslado
        // del periodo y no debe volver a apropiarse al fondo.
        if c.referencia
            .as_deref()
            .map(|r| r.trim().to_uppercase().starts_with("APERTURA"))
            .unwrap_or(false)
        {
            continue;
        }
        for l in &c.lineas {
            if ledger::FONDO_PASIVO_ACCOUNTS.contains(&l.cuenta.as_str()) && l.credito > Decimal::ZERO {
                raw += l.credito;
            }
        }
    }
    ledger::round_cop(raw)
}

pub fn closing_audit_detail(period: &str, lines: &[FrontendLinea]) -> String {
    let mut ops = Vec::new();
    if lines.iter().any(|l| l.cuenta == "516005") {
        ops.push("depreciación");
    }
    if lines.iter().any(|l| l.cuenta == "519905") {
        ops.push("provisión de cartera");
    }
    if lines
        .iter()
        .any(|l| ledger::FONDO_EFECTIVO_ACCOUNTS.contains(&l.cuenta.as_str()))
    {
        ops.push("traslado al fondo");
    }
    format!("{period}: {}.", ops.join(", "))
}

pub fn validate_create_pre_entry_input(req: &CreatePreEntryRequest) -> Result<(String, String, String), ApiError> {
    let entry_type = req.entry_type.trim().to_uppercase();
    if !["CC", "RC", "CE", "NC", "DS"].contains(&entry_type.as_str()) {
        return Err(ApiError::unprocessable(
            "El tipo de comprobante debe ser CC, RC, CE, NC o DS.",
        ));
    }
    let description = req.description.trim().to_string();
    if description.is_empty() {
        return Err(ApiError::unprocessable(
            "La descripción del pre-asiento es obligatoria.",
        ));
    }
    NaiveDate::parse_from_str(req.date.trim(), "%Y-%m-%d").map_err(|_| {
        ApiError::BadRequest(format!("Fecha inválida '{}'; usa YYYY-MM-DD.", req.date))
    })?;
    let agent_raw = req.agent.trim();
    let agent: String = if agent_raw.is_empty() {
        "AGENTE_IA_EVE".into()
    } else {
        agent_raw.chars().take(60).collect()
    };
    Ok((entry_type, description, agent))
}

pub fn build_pre_entry_document(
    req: &CreatePreEntryRequest,
    total_debit: Decimal,
    tp_name: &str,
    tp_nit: &str,
    doc_ref: &str,
) -> Value {
    if let Some(doc @ Value::Object(map)) = &req.document {
        if map.contains_key("clase") && map.contains_key("numero") {
            return doc.clone();
        }
    }
    let clase = match req.entry_type.trim().to_uppercase().as_str() {
        "RC" => "RECIBO",
        "DS" => "SOPORTE",
        _ => "FACTURA",
    };
    json!({
        "clase": clase,
        "numero": doc_ref,
        "emisor": tp_name,
        "nit": tp_nit,
        "fecha": req.date.trim(),
        "items": [
            {
                "descripcion": req.description.trim(),
                "cantidad": 1,
                "valorUnitario": total_debit,
            }
        ],
        "subtotal": total_debit,
        "iva": Decimal::ZERO,
        "total": total_debit,
        "retenciones": [],
    })
}

pub fn slugify_company_name(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in name.trim().chars() {
        let lower = match ch {
            'á' | 'Á' => 'a',
            'é' | 'É' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'Ó' => 'o',
            'ú' | 'Ú' | 'ü' | 'Ü' => 'u',
            'ñ' | 'Ñ' => 'n',
            other => other.to_ascii_lowercase(),
        };
        if lower.is_ascii_alphanumeric() {
            slug.push(lower);
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let cleaned = slug.trim_matches('-').to_string();
    if cleaned.is_empty() {
        "copropiedad".into()
    } else {
        cleaned.chars().take(48).collect()
    }
}

pub fn derive_sigla(name: &str) -> String {
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if initials.len() >= 2 {
        initials
    } else {
        let fallback: String = name
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if fallback.is_empty() {
            "PH".into()
        } else {
            fallback
        }
    }
}

pub fn normalize_batch_coefficients(rows: &mut [ImportUnitRow]) {
    let sum: Decimal = rows
        .iter()
        .filter(|r| r.coeficiente > Decimal::ZERO)
        .map(|r| r.coeficiente)
        .sum();
    if sum > Decimal::ZERO && sum <= Decimal::new(11, 1) {
        let hundred = Decimal::from(100);
        for r in rows.iter_mut() {
            if r.coeficiente > Decimal::ZERO {
                r.coeficiente = (r.coeficiente * hundred).round_dp(6);
            }
        }
    }
}

pub fn default_rubros_for_company(company_id: &str, presupuesto_anual: Decimal) -> Vec<FrontendRubro> {
    let base = if presupuesto_anual > Decimal::ZERO {
        presupuesto_anual
    } else {
        Decimal::from(120_000_000)
    };
    let defs: [(&str, &str, &str, &str, i64); 12] = [
        ("ADM", "Administración y nómina", "Administración", "510506", 150),
        ("VIG", "Vigilancia y seguridad", "Portería y seguridad", "513505", 222),
        ("ASE", "Aseo y cafetería", "Zonas comunes", "513510", 58),
        ("SPU", "Servicios públicos", "Zonas comunes", "513525", 60),
        ("MAN", "Mantenimiento general", "Infraestructura", "514510", 42),
        ("ASC", "Ascensores", "Infraestructura", "514505", 30),
        ("ZON", "Zonas comunes y comunicación", "Zonas comunes", "519530", 14),
        ("SEG", "Seguros", "Administración", "513010", 12),
        ("HON", "Honorarios contables y revisoría", "Administración", "511005", 44),
        ("ASM", "Asamblea y gastos legales", "Administración", "519510", 8),
        ("FIN", "Gastos financieros", "Tesorería", "519505", 6),
        ("IMP", "Imprevistos", "Administración", "519905", 4),
    ];
    let total_weight = Decimal::from(650);
    let mut rubros: Vec<FrontendRubro> = defs
        .iter()
        .map(|(key, nombre, centro, cuenta, weight)| FrontendRubro {
            id: format!("rub-{company_id}-{key}"),
            empresa_id: company_id.into(),
            key: (*key).into(),
            nombre: (*nombre).into(),
            centro: (*centro).into(),
            cuenta: (*cuenta).into(),
            presupuesto_anual: (base * Decimal::from(*weight) / total_weight).round_dp(0),
            proveedor_nombre: String::new(),
            proveedor_id: None,
        })
        .collect();
    // QA #7: el residuo del redondeo por rubro va al mayor (ADM) para que la
    // suma sea exactamente el presupuesto anual aprobado.
    let suma: Decimal = rubros.iter().map(|r| r.presupuesto_anual).sum();
    let diff = base - suma;
    if diff != Decimal::ZERO {
        if let Some(primero) = rubros.first_mut() {
            primero.presupuesto_anual += diff;
        }
    }
    rubros
}

pub fn extract_digits(raw: &str) -> String {
    raw.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn validate_portal_image_url(raw: &str, label: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if let Some(rest) = trimmed.strip_prefix("https://") {
        if rest.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(char::is_whitespace) {
            return Err(ApiError::unprocessable(format!(
                "{label} debe ser una URL https:// válida sin espacios."
            )));
        }
        return Ok(trimmed.to_string());
    }
    let allowed_data = trimmed.starts_with("data:image/png;base64,")
        || trimmed.starts_with("data:image/jpeg;base64,")
        || trimmed.starts_with("data:image/webp;base64,");
    if allowed_data {
        if trimmed.len() > 300_000 {
            return Err(ApiError::unprocessable(format!(
                "{label} supera el tamaño máximo permitido (300 KB)."
            )));
        }
        return Ok(trimmed.to_string());
    }
    Err(ApiError::unprocessable(format!(
        "{label} debe ser una URL https:// o imagen PNG/JPEG/WebP válida."
    )))
}

pub fn validate_hex_color(raw: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("#0F766E".into());
    }
    let Some(hex) = trimmed.strip_prefix('#') else {
        return Err(ApiError::unprocessable(
            "El color primario debe tener formato hexadecimal #RRGGBB.",
        ));
    };
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ApiError::unprocessable(
            "El color primario debe tener formato hexadecimal #RRGGBB.",
        ));
    }
    Ok(format!("#{}", hex.to_ascii_uppercase()))
}

pub fn normalize_unit_lookup(raw: &str) -> String {
    raw.trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn url_encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                use std::fmt::Write;
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}

pub fn default_saas_plans() -> Vec<AdminPlanItem> {
    vec![
        AdminPlanItem {
            codigo: "PRUEBA".into(),
            nombre: "Prueba gratuita".into(),
            precio_mensual_cop: Decimal::ZERO,
            max_copropiedades_sugerido: 1,
            max_unidades_sugerido: 50,
            descripcion: "Evaluación inicial por tiempo limitado (todo incluido)".into(),
            firmas_en_plan: 0,
            propiedades_en_plan: 0,
        },
        AdminPlanItem {
            codigo: "BASICO".into(),
            nombre: "Plan Básico".into(),
            precio_mensual_cop: Decimal::from(149_000),
            max_copropiedades_sugerido: 1,
            max_unidades_sugerido: 60,
            descripcion: "Todo incluido hasta 60 unidades (portal, pagos, operación y contabilidad)".into(),
            firmas_en_plan: 0,
            propiedades_en_plan: 0,
        },
        AdminPlanItem {
            codigo: "ESTANDAR".into(),
            nombre: "Plan Estándar".into(),
            precio_mensual_cop: Decimal::from(249_000),
            max_copropiedades_sugerido: 1,
            max_unidades_sugerido: 150,
            descripcion: "Todo incluido hasta 150 unidades (PH, parcelaciones o centros comerciales)".into(),
            firmas_en_plan: 0,
            propiedades_en_plan: 0,
        },
        AdminPlanItem {
            codigo: "FIRMA".into(),
            nombre: "Plan Firma / Multi-propiedad".into(),
            precio_mensual_cop: Decimal::from(390_000),
            max_copropiedades_sugerido: 5,
            max_unidades_sugerido: 300,
            descripcion: "Hasta 5 propiedades / 300 unidades para firmas administradoras o contables".into(),
            firmas_en_plan: 0,
            propiedades_en_plan: 0,
        },
        AdminPlanItem {
            codigo: "ENTERPRISE".into(),
            nombre: "Plan Enterprise".into(),
            precio_mensual_cop: Decimal::from(790_000),
            max_copropiedades_sugerido: 20,
            max_unidades_sugerido: 1000,
            descripcion: "Operación multi-propiedad de alta escala y soporte prioritario".into(),
            firmas_en_plan: 0,
            propiedades_en_plan: 0,
        },
    ]
}

pub fn normalize_tipo_propiedad(raw: &str) -> Result<String, ApiError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "RESIDENCIAL" => Ok("RESIDENCIAL".into()),
        "PARCELACION" => Ok("PARCELACION".into()),
        "COMERCIAL" => Ok("COMERCIAL".into()),
        "MIXTO" => Ok("MIXTO".into()),
        _ => Err(ApiError::unprocessable(
            "Tipo de propiedad inválido. Usa RESIDENCIAL, PARCELACION, COMERCIAL o MIXTO.",
        )),
    }
}

pub fn normalize_organizacion_tipo(raw: &str) -> Result<String, ApiError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "PROPIEDAD_DIRECTA" => Ok("PROPIEDAD_DIRECTA".into()),
        "FIRMA_ADMINISTRADORA" => Ok("FIRMA_ADMINISTRADORA".into()),
        "FIRMA_CONTABLE" => Ok("FIRMA_CONTABLE".into()),
        _ => Err(ApiError::unprocessable(
            "Tipo de organización inválido. Usa PROPIEDAD_DIRECTA, FIRMA_ADMINISTRADORA o FIRMA_CONTABLE.",
        )),
    }
}

pub fn normalize_suscripcion_estado(raw: &str) -> Result<String, ApiError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "ACTIVA" => Ok("ACTIVA".into()),
        "PRUEBA" => Ok("PRUEBA".into()),
        "SUSPENDIDA" => Ok("SUSPENDIDA".into()),
        "VENCIDA" => Ok("VENCIDA".into()),
        _ => Err(ApiError::unprocessable(
            "Estado de suscripción inválido. Usa ACTIVA, PRUEBA, SUSPENDIDA o VENCIDA.",
        )),
    }
}

pub fn resolve_effective_plan_price(
    plan_nombre: &str,
    override_price: Option<Decimal>,
    plans: &[AdminPlanItem],
) -> Decimal {
    if let Some(ov) = override_price {
        return ledger::round_cop(ov.max(Decimal::ZERO));
    }
    let key = plan_nombre.trim().to_uppercase();
    plans
        .iter()
        .find(|p| p.codigo.eq_ignore_ascii_case(&key))
        .map(|p| ledger::round_cop(p.precio_mensual_cop))
        .unwrap_or(Decimal::ZERO)
}

pub fn resolve_effective_gateway(company: &FrontendCopropiedad) -> &'static str {
    if company.pasarela_activa.eq_ignore_ascii_case("WOMPI") {
        "WOMPI"
    } else if !company.placetopay_configurado && company.wompi_configurado {
        "WOMPI"
    } else {
        "PLACETOPAY"
    }
}

pub fn append_query_param(url: &str, key: &str, val: &str) -> String {
    let base = url.trim();
    if base.is_empty() {
        return String::new();
    }
    let sep = if base.contains('?') { '&' } else { '?' };
    format!(
        "{base}{sep}{}={}",
        url_encode_component(key),
        url_encode_component(val)
    )
}

pub fn build_wompi_checkout_url(
    public_key: &str,
    amount_in_cents: i64,
    reference: &str,
    signature_integrity: &str,
    redirect_url: Option<&str>,
) -> String {
    let mut url = format!(
        "https://checkout.wompi.co/p/?public-key={}&currency=COP&amount-in-cents={}&reference={}&signature%3Aintegrity={}",
        url_encode_component(public_key),
        amount_in_cents,
        url_encode_component(reference),
        url_encode_component(signature_integrity),
    );
    if let Some(redir) = redirect_url.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&redirect-url=");
        url.push_str(&url_encode_component(redir));
    }
    url
}

pub fn verify_wompi_event_checksum(
    properties: &[String],
    timestamp: i64,
    checksum: &str,
    data: &Value,
    events_secret: &str,
) -> Result<(), ApiError> {
    if events_secret.trim().is_empty() {
        return Err(ApiError::Unauthorized(
            "La copropiedad no tiene configurado wompiEventsSecret para verificar webhooks."
                .into(),
        ));
    }
    let mut concat = String::new();
    for path in properties {
        let mut cursor = data;
        for segment in path.split('.') {
            cursor = cursor.get(segment).unwrap_or(&Value::Null);
        }
        match cursor {
            Value::String(s) => concat.push_str(s),
            Value::Number(n) => concat.push_str(&n.to_string()),
            Value::Bool(b) => concat.push_str(if *b { "true" } else { "false" }),
            _ => {}
        }
    }
    concat.push_str(&timestamp.to_string());
    concat.push_str(events_secret.trim());
    let expected = auth::sha256_hex(&concat);
    if !expected.eq_ignore_ascii_case(checksum.trim()) {
        return Err(ApiError::Unauthorized(
            "Firma criptográfica de webhook Wompi inválida.".into(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct WompiTransactionInfo {
    pub id: String,
    pub status: String,
    pub reference: String,
    pub amount_in_cents: i64,
    pub currency: String,
    pub status_message: Option<String>,
}

/// Valida que el identificador de transacción de Wompi sea seguro antes de
/// interpolarlo en una URL saliente (previene SSRF / path traversal).
pub fn validate_wompi_tx_id(raw: &str) -> Result<String, ApiError> {
    let clean = raw.trim();
    if clean.is_empty()
        || clean.len() > 120
        || !clean
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(ApiError::BadRequest(
            "Identificador de transacción Wompi inválido.".into(),
        ));
    }
    Ok(clean.to_string())
}

/// Consulta el estado real de una transacción directamente en el API de Wompi
/// (Sandbox o Producción según la configuración de la copropiedad).
pub async fn query_wompi_transaction(
    tx_id: &str,
    sandbox: bool,
) -> Result<WompiTransactionInfo, ApiError> {
    let clean = validate_wompi_tx_id(tx_id)?;
    let host = if sandbox {
        "https://sandbox.wompi.co"
    } else {
        "https://production.wompi.co"
    };
    let url = format!("{host}/v1/transactions/{clean}");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| ApiError::Internal(format!("No se pudo inicializar cliente Wompi: {e}")))?;
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| ApiError::BadRequest(format!("No se pudo consultar Wompi: {e}")))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(ApiError::NotFound(
            "Transacción Wompi no encontrada.".into(),
        ));
    }
    if !resp.status().is_success() {
        return Err(ApiError::BadRequest(format!(
            "Wompi respondió HTTP {} al consultar la transacción.",
            resp.status().as_u16()
        )));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| ApiError::BadRequest(format!("Respuesta inválida de Wompi: {e}")))?;
    let data = body
        .get("data")
        .ok_or_else(|| ApiError::BadRequest("Respuesta de Wompi sin objeto data.".into()))?;

    let id = data
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&clean)
        .to_string();
    let status = data
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let reference = data
        .get("reference")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let amount_in_cents = data
        .get("amount_in_cents")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let currency = data
        .get("currency")
        .and_then(|v| v.as_str())
        .unwrap_or("COP")
        .trim()
        .to_ascii_uppercase();
    let status_message = data
        .get("status_message")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    Ok(WompiTransactionInfo {
        id,
        status,
        reference,
        amount_in_cents,
        currency,
        status_message,
    })
}

pub struct ComputedUnitPortalFigures {
    pub cuota_mensual: Decimal,
    pub cargado_total: Decimal,
    pub pagado_total: Decimal,
    pub saldo_actual: Decimal,
    pub descuento_pronto_pago: Decimal,
    pub total_con_descuento: Decimal,
    pub estado_cartera: String,
    pub movimientos: Vec<PortalMovimientoItem>,
}

pub fn compute_unit_portal_figures(
    company: &FrontendCopropiedad,
    unit: &FrontendUnidad,
    entries: &[FrontendComprobante],
) -> ComputedUnitPortalFigures {
    let hundred = Decimal::from(100);
    let twelve = Decimal::from(12);
    let cuota_mensual = ledger::round_cop((company.presupuesto_anual / twelve) * unit.coeficiente / hundred);

    let mut cargado_total = Decimal::ZERO;
    let mut pagado_total = Decimal::ZERO;
    let mut saldo_vencido = Decimal::ZERO;
    let mut movimientos = Vec::new();

    for c in entries {
        if c.estado != "ASENTADO" || c.empresa_id != company.id {
            continue;
        }
        let mut unit_debit = Decimal::ZERO;
        let mut unit_credit = Decimal::ZERO;
        let mut cargo_intereses = Decimal::ZERO;
        let mut desc_list: Vec<&str> = Vec::new();
        for l in &c.lineas {
            if l.unidad_id.as_deref() != Some(unit.id.as_str()) {
                continue;
            }
            if !CARTERA_ACCOUNTS.contains(&l.cuenta.as_str()) {
                continue;
            }
            unit_debit += l.debito;
            unit_credit += l.credito;
            if l.cuenta == "130515" {
                cargo_intereses += l.debito;
            }
            if !l.descripcion.trim().is_empty() {
                desc_list.push(l.descripcion.trim());
            }
        }
        if unit_debit > Decimal::ZERO || unit_credit > Decimal::ZERO {
            cargado_total += unit_debit;
            pagado_total += unit_credit;
            // M5: solo lo de periodos anteriores al actual puede estar vencido;
            // la factura del mes corriente es "Pendiente", no mora.
            if c.periodo.as_str() < company.periodo_actual.as_str() {
                saldo_vencido += unit_debit - unit_credit;
            }
            movimientos.push(PortalMovimientoItem {
                fecha: c.fecha.clone(),
                periodo: c.periodo.clone(),
                comprobante: format!("{}-{}", c.tipo, c.consecutivo),
                tipo: c.tipo.clone(),
                descripcion: if desc_list.is_empty() {
                    c.descripcion.clone()
                } else {
                    desc_list.join(" · ")
                },
                cargo: ledger::round_cop(unit_debit),
                abono: ledger::round_cop(unit_credit),
                cargo_intereses: ledger::round_cop(cargo_intereses),
                cargo_expensa: ledger::round_cop(unit_debit - cargo_intereses),
            });
        }
    }

    movimientos.sort_by(|a, b| b.fecha.cmp(&a.fecha).then_with(|| b.comprobante.cmp(&a.comprobante)));
    // T06: el saldo se calcula con los montos crudos y se redondea una sola vez.
    // Redondear cargado y pagado por separado desalineaba el portal del cierre.
    // Conservamos el signo negativo para mostrar saldo a favor en el portal.
    let saldo_actual = ledger::round_cop(cargado_total - pagado_total);
    let cargado_r = ledger::round_cop(cargado_total);
    let pagado_r = ledger::round_cop(pagado_total);

    let today_day = Utc::now().day() as i16;
    let descuento_pronto_pago = if saldo_actual > Decimal::ZERO
        && company.descuento_pronto_pago_pct > Decimal::ZERO
        && today_day <= company.dia_corte_pronto_pago
    {
        let base_desc = cuota_mensual.min(saldo_actual);
        ledger::round_cop(base_desc * company.descuento_pronto_pago_pct / hundred)
    } else {
        Decimal::ZERO
    };
    let total_con_descuento = (saldo_actual - descuento_pronto_pago).max(Decimal::ZERO);

    let estado_cartera = if unit.cartera_congelada {
        "CONGELADA".into()
    } else if saldo_actual <= Decimal::ZERO {
        "AL_DIA".into()
    } else if saldo_vencido > Decimal::ZERO {
        "EN_MORA".into()
    } else {
        "PENDIENTE".into()
    };

    ComputedUnitPortalFigures {
        cuota_mensual,
        cargado_total: cargado_r,
        pagado_total: pagado_r,
        saldo_actual,
        descuento_pronto_pago,
        total_con_descuento,
        estado_cartera,
        movimientos,
    }
}

pub fn build_portal_rc_lines(
    unit: &FrontendUnidad,
    pagador_id: &str,
    referencia: &str,
    monto_pagado: Decimal,
    monto_descuento: Decimal,
) -> Vec<FrontendLinea> {
    let mut lines = vec![FrontendLinea {
        id: "l-1".into(),
        cuenta: "111005".into(),
        descripcion: format!("Recaudo en línea portal · {referencia}"),
        debito: monto_pagado,
        credito: Decimal::ZERO,
        tercero_id: Some(pagador_id.to_string()),
        unidad_id: Some(unit.id.clone()),
        rubro_id: None,
    }];
    if monto_descuento > Decimal::ZERO {
        lines.push(FrontendLinea {
            id: "l-2".into(),
            cuenta: "417035".into(),
            descripcion: format!("Descuento pronto pago · {referencia}"),
            debito: monto_descuento,
            credito: Decimal::ZERO,
            tercero_id: Some(pagador_id.to_string()),
            unidad_id: Some(unit.id.clone()),
            rubro_id: None,
        });
    }
    let idx = lines.len() + 1;
    lines.push(FrontendLinea {
        id: format!("l-{idx}"),
        cuenta: "130505".into(),
        descripcion: format!("Pago expensas unidad {} {} · {referencia}", unit.torre, unit.numero),
        debito: Decimal::ZERO,
        credito: monto_pagado + monto_descuento,
        tercero_id: Some(pagador_id.to_string()),
        unidad_id: Some(unit.id.clone()),
        rubro_id: None,
    });
    lines
}

/// Saldos netos de cartera por (periodo, cuenta) de una unidad, desde la
/// lista de comprobantes (solo cuentas 130505/130510/130515/130520 con saldo > 0).
pub fn saldos_cartera_unidad(
    comprobantes: &[FrontendComprobante],
    company_id: &str,
    unidad_id: &str,
) -> Vec<(String, String, Decimal)> {
    use std::collections::BTreeMap;
    let mut mapa: BTreeMap<(String, String), Decimal> = BTreeMap::new();
    for c in comprobantes {
        if c.estado != "ASENTADO" || c.empresa_id != company_id {
            continue;
        }
        for l in &c.lineas {
            if l.unidad_id.as_deref() != Some(unidad_id) {
                continue;
            }
            if !["130505", "130510", "130515", "130520"].contains(&l.cuenta.as_str()) {
                continue;
            }
            *mapa
                .entry((c.periodo.clone(), l.cuenta.clone()))
                .or_default() += l.debito - l.credito;
        }
    }
    mapa.into_iter()
        .map(|((p, cuenta), s)| (p, cuenta, s))
        .filter(|x| x.2 > Decimal::ZERO)
        .collect()
}

/// Asigna un abono (monto + descuento) a los saldos de cartera más antiguos
/// primero; el remanente sin saldo previo se acredita a 130505.
pub fn asignar_credito_desde_saldos(
    saldos: &[(String, String, Decimal)],
    monto: Decimal,
    descuento: Decimal,
) -> Vec<(String, Decimal)> {
    let total = monto + descuento;
    let mut buckets: Vec<(String, String, Decimal)> = saldos
        .iter()
        .filter(|x| x.2 > Decimal::ZERO)
        .cloned()
        .collect();
    buckets.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut out: Vec<(String, Decimal)> = Vec::new();
    let mut restante = total;
    for (_, cuenta, saldo) in buckets {
        if restante <= Decimal::ZERO {
            break;
        }
        let aplica = saldo.min(restante);
        if aplica > Decimal::ZERO {
            out.push((cuenta, aplica));
            restante -= aplica;
        }
    }
    if restante > Decimal::ZERO {
        if let Some(e) = out.iter_mut().find(|(c, _)| c == "130505") {
            e.1 += restante;
        } else {
            out.push(("130505".into(), restante));
        }
    }
    out
}

/// Igual que `build_portal_rc_lines` pero acreditando cada cuenta de cartera
/// según la asignación calculada (ordinaria 130505, extraordinaria 130510, …).
pub fn build_portal_rc_lines_asignadas(
    unit: &FrontendUnidad,
    pagador_id: &str,
    referencia: &str,
    monto_pagado: Decimal,
    monto_descuento: Decimal,
    asignaciones: &[(String, Decimal)],
) -> Vec<FrontendLinea> {
    let mut lines = vec![FrontendLinea {
        id: "l-1".into(),
        cuenta: "111005".into(),
        descripcion: format!("Recaudo en línea portal · {referencia}"),
        debito: monto_pagado,
        credito: Decimal::ZERO,
        tercero_id: Some(pagador_id.to_string()),
        unidad_id: Some(unit.id.clone()),
        rubro_id: None,
    }];
    if monto_descuento > Decimal::ZERO {
        lines.push(FrontendLinea {
            id: "l-2".into(),
            cuenta: "417035".into(),
            descripcion: format!("Descuento pronto pago · {referencia}"),
            debito: monto_descuento,
            credito: Decimal::ZERO,
            tercero_id: Some(pagador_id.to_string()),
            unidad_id: Some(unit.id.clone()),
            rubro_id: None,
        });
    }
    for (i, (cuenta, valor)) in asignaciones.iter().enumerate() {
        lines.push(FrontendLinea {
            id: format!("l-cr-{}", i + 1),
            cuenta: cuenta.clone(),
            descripcion: format!(
                "Pago expensas unidad {} {} · {referencia}",
                unit.torre, unit.numero
            ),
            debito: Decimal::ZERO,
            credito: *valor,
            tercero_id: Some(pagador_id.to_string()),
            unidad_id: Some(unit.id.clone()),
            rubro_id: None,
        });
    }
    lines
}

/// Distribuye una cuota extraordinaria entre unidades (sin congeladas).
/// Devuelve los montos alineados con `coeficientes`/`congeladas` (None = omitida).
pub fn distribuir_cuota_extraordinaria_valores(
    coeficientes: &[Decimal],
    congeladas: &[bool],
    monto_total: Option<Decimal>,
    monto_por_unidad: Option<Decimal>,
    distribucion: &str,
) -> Result<(Vec<Option<Decimal>>, usize), ApiError> {
    let modo = distribucion.trim().to_ascii_uppercase();
    let fijo = modo == "FIJO" || (monto_por_unidad.is_some() && monto_total.is_none());
    let omitidas = congeladas.iter().filter(|c| **c).count();
    let mut montos: Vec<Option<Decimal>> = Vec::with_capacity(coeficientes.len());
    if fijo {
        let por_unidad = ledger::round_cop(monto_por_unidad.unwrap_or(Decimal::ZERO));
        if por_unidad <= Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "Indica el monto por unidad de la cuota extraordinaria.",
            ));
        }
        for i in 0..coeficientes.len() {
            montos.push(if congeladas.get(i).copied().unwrap_or(false) {
                None
            } else {
                Some(por_unidad)
            });
        }
    } else {
        let total = ledger::round_cop(monto_total.unwrap_or(Decimal::ZERO));
        if total <= Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "Indica el monto total de la cuota extraordinaria.",
            ));
        }
        let hundred = Decimal::from(100);
        let mut suma = Decimal::ZERO;
        for (i, coef) in coeficientes.iter().enumerate() {
            if congeladas.get(i).copied().unwrap_or(false) || *coef <= Decimal::ZERO {
                montos.push(None);
                continue;
            }
            let valor = ledger::round_cop(total * coef / hundred);
            suma += valor;
            montos.push(Some(valor));
        }
        // Ajuste de redondeo sobre la unidad de mayor coeficiente.
        let diff = total - suma;
        if diff != Decimal::ZERO {
            let idx_max = montos
                .iter()
                .enumerate()
                .filter_map(|(i, m)| m.map(|_| i))
                .max_by(|&a, &b| {
                    coeficientes[a]
                        .partial_cmp(&coeficientes[b])
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            if let Some(idx) = idx_max {
                let ajustado = montos[idx].unwrap() + diff;
                if ajustado <= Decimal::ZERO {
                    return Err(ApiError::unprocessable(
                        "El monto total es demasiado bajo para distribuirlo por coeficiente.",
                    ));
                }
                montos[idx] = Some(ajustado);
            }
        }
    }
    if montos.iter().all(|m| m.is_none()) {
        return Err(ApiError::unprocessable(
            "No hay unidades activas para cargar la cuota extraordinaria.",
        ));
    }
    Ok((montos, omitidas))
}

pub fn inbound_email_domain() -> String {
    std::env::var("INBOUND_EMAIL_DOMAIN")
        .ok()
        .map(|s| s.trim().trim_start_matches('@').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "facturas.tudominio.com".to_string())
}

pub fn inbound_email_configured() -> bool {
    std::env::var("INBOUND_EMAIL_DOMAIN").is_ok_and(|s| !s.trim().is_empty())
        && std::env::var("INBOUND_EMAIL_SECRET").is_ok_and(|s| !s.trim().is_empty())
}

pub fn extract_email_address(raw: &str) -> String {
    let trimmed = raw.trim();
    if let (Some(lt), Some(gt)) = (trimmed.rfind('<'), trimmed.rfind('>')) {
        if gt > lt {
            return trimmed[lt + 1..gt].trim().to_ascii_lowercase();
        }
    }
    trimmed.to_ascii_lowercase()
}

pub fn is_sender_authorized(allowed_csv: &str, sender_email: &str) -> bool {
    let clean = allowed_csv.trim();
    if clean.is_empty() {
        return true;
    }
    let sender = extract_email_address(sender_email);
    let sender_domain = sender.split('@').nth(1).unwrap_or("");
    clean.split([',', ';', '\n'])
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .any(|rule| {
            let rule_norm = rule.trim_start_matches('@');
            sender == rule || (!sender_domain.is_empty() && sender_domain == rule_norm)
        })
}

fn round_cop_100(val: Decimal) -> Decimal {
    let hundred = Decimal::from(100);
    (val / hundred).round() * hundred
}

pub fn build_ubl_pre_entry_lines(
    parsed: &crate::ubl::ParsedUblInvoice,
    tercero_id: Option<&str>,
    tercero_rates: Option<(Decimal, Decimal, Decimal)>,
) -> Vec<FrontendLinea> {
    let subtotal = parsed.subtotal.max(Decimal::ZERO);
    let iva = parsed.iva.max(Decimal::ZERO);
    let otros = parsed.otros_impuestos.max(Decimal::ZERO);
    let total = subtotal + iva + otros;
    let cuenta_gasto = crate::ubl::suggest_expense_account(&parsed.descripcion);
    let tid = tercero_id.map(|s| s.to_string());

    let mut ret_lines: Vec<(&'static str, String, Decimal)> = Vec::new();
    if let Some((rf_pct, ri_pct, riva_pct)) = tercero_rates {
        let hundred = Decimal::from(100);
        if rf_pct > Decimal::ZERO && subtotal > Decimal::ZERO {
            let val = round_cop_100((subtotal * rf_pct) / hundred);
            if val > Decimal::ZERO {
                ret_lines.push(("236540", format!("ReteFuente {rf_pct}%"), val));
            }
        }
        if ri_pct > Decimal::ZERO && subtotal > Decimal::ZERO {
            let val = round_cop_100((subtotal * ri_pct) / hundred);
            if val > Decimal::ZERO {
                ret_lines.push(("236801", format!("ReteICA {ri_pct}%"), val));
            }
        }
        if riva_pct > Decimal::ZERO && iva > Decimal::ZERO {
            let val = round_cop_100((iva * riva_pct) / hundred);
            if val > Decimal::ZERO {
                ret_lines.push(("236705", format!("ReteIVA {riva_pct}%"), val));
            }
        }
    }

    let total_ret: Decimal = ret_lines.iter().map(|(_, _, v)| *v).sum();
    let neto_pagar = (total - total_ret).max(Decimal::ZERO);

    let mut lines = Vec::new();
    let base_debit = subtotal + otros;
    if base_debit > Decimal::ZERO {
        lines.push(FrontendLinea {
            id: format!("l-{}", lines.len() + 1),
            cuenta: cuenta_gasto.to_string(),
            descripcion: parsed.descripcion.clone(),
            debito: base_debit,
            credito: Decimal::ZERO,
            tercero_id: tid.clone(),
            unidad_id: None,
            rubro_id: None,
        });
    }
    if iva > Decimal::ZERO {
        lines.push(FrontendLinea {
            id: format!("l-{}", lines.len() + 1),
            cuenta: "135515".to_string(),
            descripcion: "IVA descontable en compras/servicios".to_string(),
            debito: iva,
            credito: Decimal::ZERO,
            tercero_id: tid.clone(),
            unidad_id: None,
            rubro_id: None,
        });
    }
    if neto_pagar > Decimal::ZERO {
        lines.push(FrontendLinea {
            id: format!("l-{}", lines.len() + 1),
            cuenta: "220505".to_string(),
            descripcion: "Proveedores nacionales".to_string(),
            debito: Decimal::ZERO,
            credito: neto_pagar,
            tercero_id: tid.clone(),
            unidad_id: None,
            rubro_id: None,
        });
    }
    for (cuenta, desc, val) in ret_lines {
        lines.push(FrontendLinea {
            id: format!("l-{}", lines.len() + 1),
            cuenta: cuenta.to_string(),
            descripcion: desc,
            debito: Decimal::ZERO,
            credito: val,
            tercero_id: tid.clone(),
            unidad_id: None,
            rubro_id: None,
        });
    }
    lines
}

/// Documento completo que espera la Bandeja (DocumentoView): clase, fecha,
/// items y retenciones. Sin estos campos la vista tronaba (.split/.map sobre
/// undefined). Las retenciones se derivan de las líneas 2365xx/2367xx/2368xx.
pub fn ubl_documento_json(
    parsed: &crate::ubl::ParsedUblInvoice,
    lineas: &[FrontendLinea],
    remitente: &str,
    asunto: &str,
) -> serde_json::Value {
    use serde_json::json;
    let retenciones: Vec<serde_json::Value> = lineas
        .iter()
        .filter_map(|l| {
            let (nombre, base) = match l.cuenta.as_str() {
                "236540" => ("ReteFuente", parsed.subtotal),
                "236801" => ("ReteICA", parsed.subtotal),
                "236705" => ("ReteIVA", parsed.iva),
                _ => return None,
            };
            let tarifa_raw = l
                .descripcion
                .split_whitespace()
                .next_back()
                .unwrap_or("0")
                .trim_end_matches('%');
            let tarifa: Decimal = tarifa_raw.parse().unwrap_or(Decimal::ZERO);
            Some(json!({
                "nombre": nombre,
                "base": base,
                "tarifa": tarifa,
                "valor": l.credito,
                "cuenta": l.cuenta,
            }))
        })
        .collect();
    let items = if parsed.subtotal > Decimal::ZERO || !parsed.descripcion.is_empty() {
        vec![json!({
            "descripcion": parsed.descripcion,
            "cantidad": 1,
            "valorUnitario": parsed.subtotal,
        })]
    } else {
        Vec::new()
    };
    json!({
        "clase": "FACTURA",
        "numero": parsed.numero,
        "fecha": parsed.fecha,
        "cufe": parsed.cufe,
        "emisor": parsed.emisor,
        "nit": parsed.emisor_nit,
        "items": items,
        "subtotal": parsed.subtotal,
        "iva": parsed.iva,
        "otrosImpuestos": parsed.otros_impuestos,
        "total": parsed.total,
        "retenciones": retenciones,
        "remitenteCorreo": remitente,
        "asuntoCorreo": asunto,
    })
}

impl Store {
    pub async fn whatsapp_upsert_contacto(
        &self,
        input: &crate::domain::models::WhatsappContactoInput,
    ) -> Result<crate::domain::models::WhatsappContacto, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_upsert_contacto(input).await,
            Store::Postgres(p) => p.whatsapp_upsert_contacto(input).await,
        }
    }

    pub async fn whatsapp_contactos_por_telefono(
        &self,
        telefono: &str,
    ) -> Result<Vec<crate::domain::models::WhatsappContacto>, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_contactos_por_telefono(telefono).await,
            Store::Postgres(p) => p.whatsapp_contactos_por_telefono(telefono).await,
        }
    }

    pub async fn whatsapp_registrar_mensaje(
        &self,
        input: &crate::domain::models::WhatsappMensajeInput,
    ) -> Result<bool, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_registrar_mensaje(input).await,
            Store::Postgres(p) => p.whatsapp_registrar_mensaje(input).await,
        }
    }

    pub async fn whatsapp_actualizar_estado_mensaje(
        &self,
        wamid: &str,
        estado: &str,
    ) -> Result<(), ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_actualizar_estado_mensaje(wamid, estado).await,
            Store::Postgres(p) => p.whatsapp_actualizar_estado_mensaje(wamid, estado).await,
        }
    }

    pub async fn whatsapp_registrar_comprobante(
        &self,
        input: &crate::domain::models::WhatsappComprobanteInput,
    ) -> Result<crate::domain::models::WhatsappComprobante, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_registrar_comprobante(input).await,
            Store::Postgres(p) => p.whatsapp_registrar_comprobante(input).await,
        }
    }

    pub async fn whatsapp_listar_comprobantes(
        &self,
        empresa_id: &str,
    ) -> Result<Vec<crate::domain::models::WhatsappComprobante>, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_listar_comprobantes(empresa_id).await,
            Store::Postgres(p) => p.whatsapp_listar_comprobantes(empresa_id).await,
        }
    }

    pub async fn whatsapp_obtener_comprobante(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
    ) -> Result<Option<crate::domain::models::WhatsappComprobante>, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_obtener_comprobante(empresa_id, comprobante_id).await,
            Store::Postgres(p) => p.whatsapp_obtener_comprobante(empresa_id, comprobante_id).await,
        }
    }

    pub async fn whatsapp_listar_sin_asignar(
        &self,
    ) -> Result<Vec<crate::domain::models::WhatsappComprobante>, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_listar_sin_asignar().await,
            Store::Postgres(p) => p.whatsapp_listar_sin_asignar().await,
        }
    }

    pub async fn whatsapp_obtener_global(
        &self,
        comprobante_id: &str,
    ) -> Result<Option<crate::domain::models::WhatsappComprobante>, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_obtener_global(comprobante_id).await,
            Store::Postgres(p) => p.whatsapp_obtener_global(comprobante_id).await,
        }
    }

    pub async fn whatsapp_asignar(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
        unidad_id: Option<&str>,
    ) -> Result<crate::domain::models::WhatsappComprobante, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_asignar(empresa_id, comprobante_id, unidad_id).await,
            Store::Postgres(p) => p.whatsapp_asignar(empresa_id, comprobante_id, unidad_id).await,
        }
    }

    pub async fn whatsapp_textos_recientes(
        &self,
        telefono: &str,
    ) -> Result<Vec<String>, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_textos_recientes(telefono).await,
            Store::Postgres(p) => p.whatsapp_textos_recientes(telefono).await,
        }
    }

    pub async fn whatsapp_resolver_unidad(
        &self,
        empresa_id: Option<&str>,
        torre: Option<&str>,
        numero: &str,
    ) -> Result<Vec<(String, String)>, ApiError> {
        match self {
            Store::Memory(m) => m.whatsapp_resolver_unidad(empresa_id, torre, numero).await,
            Store::Postgres(p) => p.whatsapp_resolver_unidad(empresa_id, torre, numero).await,
        }
    }

    pub async fn cuota_extraordinaria_crear(
        &self,
        company_id: &str,
        req: crate::domain::CuotaExtraordinariaRequest,
        actor: &str,
    ) -> Result<crate::domain::CuotaExtraordinariaResult, ApiError> {
        match self {
            Store::Memory(m) => m.cuota_extraordinaria_crear(company_id, req, actor).await,
            Store::Postgres(p) => p.cuota_extraordinaria_crear(company_id, req, actor).await,
        }
    }

    pub async fn whatsapp_marcar_asentado(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
        comprobante_rc_id: Option<&str>,
        pago_reportado_id: Option<&str>,
        unidad_confirmada_id: Option<&str>,
    ) -> Result<crate::domain::models::WhatsappComprobante, ApiError> {
        match self {
            Store::Memory(m) => {
                m.whatsapp_marcar_asentado(
                    empresa_id,
                    comprobante_id,
                    comprobante_rc_id,
                    pago_reportado_id,
                    unidad_confirmada_id,
                )
                .await
            }
            Store::Postgres(p) => {
                p.whatsapp_marcar_asentado(
                    empresa_id,
                    comprobante_id,
                    comprobante_rc_id,
                    pago_reportado_id,
                    unidad_confirmada_id,
                )
                .await
            }
        }
    }
}
