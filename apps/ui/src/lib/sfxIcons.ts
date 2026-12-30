import type { SoundEffect } from "@djmesrc/domain";

export const sfxIcons = [
  { id: "wave", label: "Sound wave" },
  { id: "horn", label: "Air horn" },
  { id: "applause", label: "Applause" },
  { id: "drum", label: "Drum" },
  { id: "bell", label: "Bell" },
  { id: "trophy", label: "Winner" },
  { id: "laser", label: "Laser" },
  { id: "whoosh", label: "Whoosh" },
  { id: "buzzer", label: "Buzzer" },
  { id: "mic", label: "Voice" },
  { id: "siren", label: "Siren" },
  { id: "laugh", label: "Laugh" },
];

// English and Malay words that people commonly use in sound file names.
const nameHints: [RegExp, string][] = [
  [/air ?horn|\bhorn|\bhon\b/i, "horn"],
  [/applau|clap|tepuk|cheer|crowd|sorak/i, "applause"],
  [/drum|rimshot|snare|kick|gendang|kompang/i, "drum"],
  [/bell|chime|\bding|loceng|notif/i, "bell"],
  [/win|trophy|fanfare|ta-?da|award|menang|juara|hadiah/i, "trophy"],
  [/laser|\bzap|\bpew/i, "laser"],
  [/whoosh|swoosh|swish|sweep|transition|angin/i, "whoosh"],
  [/buzz|wrong|error|fail|salah/i, "buzzer"],
  [/mic|voice|vocal|announce|suara|intro|pengumuman/i, "mic"],
  [/siren|alarm|alert|kecemasan/i, "siren"],
  [/laugh|haha|gelak|ketawa/i, "laugh"],
];

export function sfxIconFor(effect: Pick<SoundEffect, "name" | "icon">): string {
  if (effect.icon && sfxIcons.some(icon => icon.id === effect.icon)) return effect.icon;
  const name = effect.name.replaceAll("_", " ");
  return nameHints.find(([pattern]) => pattern.test(name))?.[1] ?? "wave";
}
