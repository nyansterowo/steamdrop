import FileImage from "@lucide/svelte/icons/file-image";
import FilePlay from "@lucide/svelte/icons/file-play";
import FileMusic from "@lucide/svelte/icons/file-music";
import FileArchive from "@lucide/svelte/icons/file-archive";
import FileText from "@lucide/svelte/icons/file-text";
import FileCode from "@lucide/svelte/icons/file-code";
import FileSpreadsheet from "@lucide/svelte/icons/file-spreadsheet";
import FileCog from "@lucide/svelte/icons/file-cog";
import FileIcon from "@lucide/svelte/icons/file";

const groups = [
  [FileImage, "png jpg jpeg gif webp bmp svg heic ico tif tiff psd"],
  [FilePlay, "mp4 mkv avi mov webm wmv flv m4v"],
  [FileMusic, "mp3 wav flac ogg m4a aac opus wma"],
  [FileArchive, "zip rar 7z tar gz xz bz2 zst iso"],
  [FileText, "txt md pdf doc docx rtf odt log epub"],
  [FileCode, "js ts rs py json html css cpp c h cs java go lua toml yaml yml xml sh bat ps1"],
  [FileSpreadsheet, "xls xlsx csv ods"],
  [FileCog, "exe msi dll apk dmg deb"],
];

const byExt = new Map(groups.flatMap(([icon, list]) => list.split(" ").map(e => [e, icon])));

export function splitName(name) {
  const i = name.lastIndexOf(".");
  if (i <= 0 || i === name.length - 1) return { base: name, ext: "" };
  return { base: name.slice(0, i), ext: name.slice(i + 1).toLowerCase() };
}

export function iconFor(ext) {
  return byExt.get(ext) ?? FileIcon;
}
