export function SfxIcon({ id, size = 24 }: { id: string; size?: number }) {
  return <svg width={size} height={size} aria-hidden="true"><use href={`/assets/sfx-icons.svg#${id}`} /></svg>;
}
