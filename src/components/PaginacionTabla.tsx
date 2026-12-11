import { Btn } from './ui';

/** Botón "Mostrar más" para tablas paginadas incrementalmente (T17). */
export function BotonMostrarMas({
  visibles,
  total,
  onMostrarMas,
}: {
  visibles: number;
  total: number;
  onMostrarMas: () => void;
}) {
  if (visibles >= total) return null;
  return (
    <div style={{ display: 'flex', justifyContent: 'center', padding: '10px 0 2px' }}>
      <Btn size="sm" variant="outline" onClick={onMostrarMas}>
        Mostrar más ({visibles} de {total})
      </Btn>
    </div>
  );
}
