import { Checkbox } from "@self-study/ui/Checkbox";

export interface MaterialOption {
  id: string;
  title: string;
}

export interface MaterialPickerProps {
  sources: MaterialOption[];
  selectedIds: string[];
  onChange: (ids: string[]) => void;
  max?: number;
}

export function MaterialPicker({ sources, selectedIds, onChange, max = 2 }: MaterialPickerProps) {
  function toggle(id: string, checked: boolean) {
    if (checked) {
      if (selectedIds.includes(id) || selectedIds.length >= max) return;
      onChange([...selectedIds, id]);
      return;
    }
    onChange(selectedIds.filter((item) => item !== id));
  }

  if (sources.length === 0) {
    return <p className="text-body-sm text-text-muted">Upload a book or notes for this subject first.</p>;
  }

  return (
    <div className="flex flex-col gap-xs" data-testid="material-picker">
      <p className="text-label-sm text-text-muted">
        {selectedIds.length
          ? `${selectedIds.length} of ${max} materials. Topics below come from the ones you check.`
          : `Check up to ${max} materials before you pick topics.`}
      </p>
      <ul className="flex max-h-40 list-none flex-col gap-xs overflow-y-auto rounded-md border border-border bg-surface p-sm">
        {sources.map((source) => {
          const checked = selectedIds.includes(source.id);
          const blocked = !checked && selectedIds.length >= max;
          return (
            <li key={source.id} className="min-w-0">
              <Checkbox
                label={source.title}
                checked={checked}
                disabled={blocked}
                onChange={(event) => toggle(source.id, event.target.checked)}
              />
            </li>
          );
        })}
      </ul>
    </div>
  );
}
