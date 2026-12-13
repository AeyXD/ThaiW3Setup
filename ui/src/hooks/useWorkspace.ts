import { useCallback, useEffect, useRef, useState } from "react";
import { effectiveFontForSlot, effectiveFontMix, uniqueActiveFonts } from "../lib/fontMix";
import {
  detectGames,
  getCompatStatus,
  getFontFamilyGlyphs,
  getFontGlyphs,
  getFontsInfo,
  getInstallStatus,
  getPreviewScenesAssets,
  identifyGame,
  listCompatMods,
  loadOptions,
  resetOptions,
  saveOptions,
} from "../lib/ipc";
import type {
  CompatModDto,
  FontAtlas,
  FontFamilyAtlas,
  FontMixConfig,
  FontsMeta,
  GameInfo,
  InstallOptions,
  InstallStatus,
  PatchStatusDto,
  PreviewAssetsMeta,
} from "../lib/types";

export interface WorkspaceState {
  ready: boolean;
  options: InstallOptions | null;
  games: GameInfo[];
  currentGame: GameInfo | null;
  status: InstallStatus | null;
  fontsMeta: FontsMeta | null;
  fontAtlas: FontAtlas | null;
  fontFamilies: Record<string, FontFamilyAtlas>;
  previewAssets: PreviewAssetsMeta | null;
  compatMods: CompatModDto[];
  compatStatuses: PatchStatusDto[];
  updateOptions: (patch: Partial<InstallOptions>) => void;
  setOptionsFull: (next: InstallOptions) => void;
  selectGamePath: (path: string) => Promise<void>;
  refreshGames: () => Promise<void>;
  refreshStatus: (gamePathOverride?: string) => Promise<void>;
  resetAllOptions: () => Promise<void>;
  ensureFontFamily: (fontKey: string) => Promise<FontFamilyAtlas | null>;
}

export function useWorkspace(): WorkspaceState {
  const [ready, setReady] = useState(false);
  const [options, setOptions] = useState<InstallOptions | null>(null);
  const [games, setGames] = useState<GameInfo[]>([]);
  const [currentGame, setCurrentGame] = useState<GameInfo | null>(null);
  const [status, setStatus] = useState<InstallStatus | null>(null);
  const [fontsMeta, setFontsMeta] = useState<FontsMeta | null>(null);
  const [fontAtlas, setFontAtlas] = useState<FontAtlas | null>(null);
  const [fontFamilies, setFontFamilies] = useState<Record<string, FontFamilyAtlas>>({});
  const [previewAssets, setPreviewAssets] = useState<PreviewAssetsMeta | null>(null);
  const [compatMods, setCompatMods] = useState<CompatModDto[]>([]);
  const [compatStatuses, setCompatStatuses] = useState<PatchStatusDto[]>([]);
  const saveTimer = useRef<number | null>(null);
  const familyCacheRef = useRef<Record<string, FontFamilyAtlas>>({});
  const inFlightFamilyRef = useRef<Record<string, Promise<FontFamilyAtlas | null>>>({});

  const ensureFontFamily = useCallback(async (fontKey: string): Promise<FontFamilyAtlas | null> => {
    if (!fontKey) return null;
    const cached = familyCacheRef.current[fontKey];
    if (cached) return cached;
    const inflight = inFlightFamilyRef.current[fontKey];
    if (inflight) return inflight;

    const req = getFontFamilyGlyphs(fontKey)
      .then((fam) => {
        familyCacheRef.current = { ...familyCacheRef.current, [fontKey]: fam };
        setFontFamilies((prev) => (prev[fontKey] ? prev : { ...prev, [fontKey]: fam }));
        return fam;
      })
      .catch(() => null)
      .finally(() => {
        delete inFlightFamilyRef.current[fontKey];
      });

    inFlightFamilyRef.current[fontKey] = req;
    return req;
  }, []);

  const refreshStatusFor = useCallback(async (gamePath: string, fontMix?: FontMixConfig) => {
    if (!gamePath) {
      setCurrentGame(null);
      setStatus(null);
      setCompatStatuses([]);
      return;
    }
    try {
      const [info, st, cs] = await Promise.all([
        identifyGame(gamePath),
        getInstallStatus(gamePath),
        getCompatStatus(gamePath, fontMix?.base, fontMix),
      ]);
      setCurrentGame(info);
      setStatus(st);
      setCompatStatuses(cs);
    } catch {
      setStatus(null);
    }
  }, []);

  useEffect(() => {
    let alive = true;
    (async () => {
      const [opts, detected, meta, cMods, prevAssets] = await Promise.all([
        loadOptions(),
        detectGames(),
        getFontsInfo(),
        listCompatMods(),
        getPreviewScenesAssets().catch(() => null),
      ]);
      if (!alive) return;
      let resolvedOpts = opts;
      if (!resolvedOpts.game_path) {
        const firstSupported = detected.find((g) => g.supported) ?? detected[0];
        if (firstSupported) {
          resolvedOpts = { ...resolvedOpts, game_path: firstSupported.path };
          saveOptions(resolvedOpts).catch(() => {});
        }
      }
      setOptions(resolvedOpts);
      setGames(detected);
      setFontsMeta(meta);
      setCompatMods(cMods);
      setPreviewAssets(prevAssets);
      setReady(true);
      if (resolvedOpts.game_path) {
        refreshStatusFor(resolvedOpts.game_path, effectiveFontMix(resolvedOpts));
      }
    })();
    return () => {
      alive = false;
    };
  }, [refreshStatusFor]);

  const dialogFontKey = options ? effectiveFontForSlot(options, "dialog") : "";
  const activeFontsKey = options ? uniqueActiveFonts(options).join("|") : "";

  useEffect(() => {
    if (!dialogFontKey) return;
    let alive = true;
    getFontGlyphs(dialogFontKey)
      .then((atlas) => {
        if (alive) setFontAtlas(atlas);
      })
      .catch(() => {
        if (alive) setFontAtlas(null);
      });
    return () => {
      alive = false;
    };
  }, [dialogFontKey]);

  useEffect(() => {
    if (!activeFontsKey) return;
    for (const k of activeFontsKey.split("|")) {
      if (k) void ensureFontFamily(k);
    }
  }, [activeFontsKey, ensureFontFamily]);

  const compatMixKey = options ? JSON.stringify(effectiveFontMix(options)) : "";
  const currentGamePath = options?.game_path ?? "";
  useEffect(() => {
    if (!ready || !currentGamePath || !compatMixKey) return;
    const mix = JSON.parse(compatMixKey) as FontMixConfig;
    let alive = true;
    getCompatStatus(currentGamePath, mix.base, mix)
      .then((cs) => {
        if (alive) setCompatStatuses(cs);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [ready, currentGamePath, compatMixKey]);

  const scheduleSave = useCallback((next: InstallOptions) => {
    if (saveTimer.current !== null) {
      window.clearTimeout(saveTimer.current);
    }
    saveTimer.current = window.setTimeout(() => {
      saveOptions(next).catch(() => {});
    }, 240);
  }, []);

  const updateOptions = useCallback(
    (patch: Partial<InstallOptions>) => {
      setOptions((prev) => {
        if (!prev) return prev;
        const next = { ...prev, ...patch };
        scheduleSave(next);
        return next;
      });
    },
    [scheduleSave],
  );

  const setOptionsFull = useCallback((next: InstallOptions) => {
    setOptions(next);
    saveOptions(next).catch(() => {});
  }, []);

  const selectGamePath = useCallback(
    async (path: string) => {
      const info = await identifyGame(path);
      const canonical = info.path || path;
      setCurrentGame(info);
      setOptions((prev) => {
        if (!prev) return prev;
        const next = { ...prev, game_path: canonical };
        saveOptions(next).catch(() => {});
        return next;
      });
      await refreshStatusFor(canonical, options ? effectiveFontMix(options) : undefined);
    },
    [options, refreshStatusFor],
  );

  const refreshGames = useCallback(async () => {
    const detected = await detectGames();
    setGames(detected);
  }, []);

  const refreshStatus = useCallback(
    async (gamePathOverride?: string) => {
      const p = gamePathOverride ?? options?.game_path ?? "";
      await refreshStatusFor(p, options ? effectiveFontMix(options) : undefined);
    },
    [options, refreshStatusFor],
  );

  const resetAllOptions = useCallback(async () => {
    const fresh = await resetOptions();
    setOptions(fresh);
    if (fresh.game_path) {
      await refreshStatusFor(fresh.game_path, effectiveFontMix(fresh));
    }
  }, [refreshStatusFor]);

  return {
    ready,
    options,
    games,
    currentGame,
    status,
    fontsMeta,
    fontAtlas,
    fontFamilies,
    previewAssets,
    compatMods,
    compatStatuses,
    updateOptions,
    setOptionsFull,
    selectGamePath,
    refreshGames,
    refreshStatus,
    resetAllOptions,
    ensureFontFamily,
  };
}
