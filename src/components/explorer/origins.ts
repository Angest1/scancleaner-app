export const ORIGIN_META: Record<string, { label: string; cleanable: boolean }> = {
  temp: { label: "explorer.table.temp", cleanable: true },
  browsercache: { label: "explorer.table.browserCache", cleanable: true },
  devartifact: { label: "explorer.table.devArtifacts", cleanable: true },
  recyclebin: { label: "explorer.table.recycleBin", cleanable: true },
  downloads: { label: "explorer.table.downloads", cleanable: false },
  installedapps: { label: "explorer.table.apps", cleanable: false },
  system: { label: "explorer.table.system", cleanable: false },
  userother: { label: "explorer.table.user", cleanable: false },
};

export const ORIGIN_ORDER = [
  "temp",
  "browsercache",
  "devartifact",
  "recyclebin",
  "downloads",
  "installedapps",
  "system",
  "userother",
];
