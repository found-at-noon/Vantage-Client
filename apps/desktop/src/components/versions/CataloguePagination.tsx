export function CataloguePagination({
  page,
  totalPages,
  onPage,
}: {
  page: number;
  totalPages: number;
  onPage: (page: number) => void;
}) {
  return (
    <nav className="pagination" aria-label="Catalogue pages">
      <button
        type="button"
        className="page-chip"
        disabled={page <= 1}
        onClick={() => onPage(1)}
      >
        First
      </button>
      <button
        type="button"
        className="page-chip"
        disabled={page <= 1}
        onClick={() => onPage(page - 1)}
      >
        ← Prev
      </button>
      <span className="page-status mono" aria-live="polite">
        Page {page} / {totalPages}
      </span>
      <button
        type="button"
        className="page-chip"
        disabled={page >= totalPages}
        onClick={() => onPage(page + 1)}
      >
        Next →
      </button>
      <button
        type="button"
        className="page-chip"
        disabled={page >= totalPages}
        onClick={() => onPage(totalPages)}
      >
        Last
      </button>
    </nav>
  );
}
