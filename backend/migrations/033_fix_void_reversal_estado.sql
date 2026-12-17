-- Corrige comprobantes reverso (NC) referenciados por anulado_por_id de un comprobante
-- ANULADO para evitar doble reverso en balance, libro auxiliar, cartera y portal.
UPDATE comprobantes_contables
   SET estado = 'ANULADO'
 WHERE id IN (
   SELECT anulado_por_id
     FROM comprobantes_contables
    WHERE estado = 'ANULADO'
      AND anulado_por_id IS NOT NULL
 )
   AND estado = 'ASENTADO';
