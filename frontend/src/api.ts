import type {
  AreaOperationRequest,
  BiomeGenerationRules,
  BrushStrokeRequest,
  ContinentalRulesConfig,
  ExportJobStatus,
  ExportManifestResponse,
  OverviewResponse,
  StorageInfo,
  UndergroundConfig,
  ViewportGridResponse,
  WorldConfig,
} from './types';

const apiBase = `${import.meta.env.BASE_URL}api`;

async function jsonFetch<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, {
    headers: { 'Content-Type': 'application/json' },
    ...init,
  });
  if (!res.ok) {
    let msg = `HTTP ${res.status}`;
    try {
      const err = await res.json();
      if (err?.error) msg = err.error;
    } catch {
      // ignore
    }
    throw new Error(msg);
  }
  return res.json();
}

function apiUrl(path: string): string {
  return `${apiBase}${path}`;
}

export const api = {
  async listWorlds(): Promise<WorldConfig[]> {
    const data = await jsonFetch<{ worlds: WorldConfig[] }>(apiUrl('/worlds'));
    return data.worlds;
  },

  async createWorld(payload: {
    name: string;
    seed?: number;
    size_blocks?: number;
    min_y?: number;
    max_y?: number;
    sea_level?: number;
  }): Promise<WorldConfig> {
    const data = await jsonFetch<{ world: WorldConfig }>(apiUrl('/worlds'), {
      method: 'POST',
      body: JSON.stringify(payload),
    });
    return data.world;
  },

  async updateContinents(
    worldId: string,
    continentalRules: ContinentalRulesConfig,
    clearEditedTiles = false
  ): Promise<WorldConfig> {
    const data = await jsonFetch<{ world: WorldConfig }>(apiUrl(`/worlds/${worldId}/continents`), {
      method: 'PUT',
      body: JSON.stringify({
        continental_rules: continentalRules,
        clear_edited_tiles: clearEditedTiles,
      }),
    });
    return data.world;
  },

  async updateBiomeRules(
    worldId: string,
    biomeRules: BiomeGenerationRules
  ): Promise<WorldConfig> {
    const data = await jsonFetch<{ world: WorldConfig }>(apiUrl(`/worlds/${worldId}/biome-rules`), {
      method: 'PUT',
      body: JSON.stringify({ biome_rules: biomeRules }),
    });
    return data.world;
  },

  async getOverview(worldId: string, gridSize = 240, signal?: AbortSignal): Promise<OverviewResponse> {
    const res = await fetch(apiUrl(`/worlds/${worldId}/overview.bin?grid_size=${gridSize}`), { signal });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status}`);
    }
    const buf = await res.arrayBuffer();
    const view = new DataView(buf);
    const size_blocks = view.getInt32(0, true);
    const grid_size = view.getInt32(4, true);
    const sea_level = view.getInt32(8, true);
    const editedCount = view.getInt32(12, true);

    const count = grid_size * grid_size;
    let off = 16;
    const heights = new Float32Array(count);
    for (let i = 0; i < count; i++, off += 2) {
      heights[i] = view.getInt16(off, true) / 16.0;
    }
    const temperatures = new Float32Array(count);
    for (let i = 0; i < count; i++, off += 1) {
      temperatures[i] = view.getInt8(off) / 60.0;
    }
    const moistures = new Float32Array(count);
    for (let i = 0; i < count; i++, off += 1) {
      moistures[i] = view.getUint8(off) / 255.0;
    }
    const biomes = new Uint8Array(buf, off, count);
    off += count;
    const vegetation = new Uint8Array(buf, off, count);
    off += count;
    const edited_tiles: [number, number][] = [];
    for (let i = 0; i < editedCount; i++, off += 8) {
      edited_tiles.push([view.getInt32(off, true), view.getInt32(off + 4, true)]);
    }

    return {
      size_blocks,
      grid_size,
      blocks_per_cell: size_blocks / grid_size,
      sea_level,
      heights,
      temperatures,
      moistures,
      biomes,
      vegetation,
      edited_tiles,
    };
  },

  async getViewport(
    worldId: string,
    centerX: number,
    centerZ: number,
    radius: number,
    step: number,
    signal?: AbortSignal
  ): Promise<ViewportGridResponse> {
    const params = new URLSearchParams({
      center_x: String(Math.round(centerX)),
      center_z: String(Math.round(centerZ)),
      radius: String(Math.round(radius)),
      step: String(Math.max(1, Math.round(step))),
    });
    const res = await fetch(apiUrl(`/worlds/${worldId}/viewport.bin?${params}`), { signal });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status}`);
    }
    const buf = await res.arrayBuffer();
    const view = new DataView(buf);
    const origin_x = view.getInt32(0, true);
    const origin_z = view.getInt32(4, true);
    const actual_step = view.getInt32(8, true);
    const width = view.getInt32(12, true);
    const depth = view.getInt32(16, true);
    const min_y = view.getInt32(20, true);
    const max_y = view.getInt32(24, true);
    const sea_level = view.getInt32(28, true);

    const count = width * depth;
    let off = 32;
    const heights = new Float32Array(count);
    for (let i = 0; i < count; i++, off += 2) {
      heights[i] = view.getInt16(off, true) / 16.0;
    }
    const temperatures = new Float32Array(count);
    for (let i = 0; i < count; i++, off += 1) {
      temperatures[i] = view.getInt8(off) / 60.0;
    }
    const moistures = new Float32Array(count);
    for (let i = 0; i < count; i++, off += 1) {
      moistures[i] = view.getUint8(off) / 255.0;
    }
    const vegetation = new Uint8Array(buf, off, count);
    off += count;
    const biomes = new Uint8Array(buf, off, count);
    off += count;
    const materials = new Uint8Array(buf, off, count);

    return {
      origin_x,
      origin_z,
      step: actual_step,
      width,
      depth,
      min_y,
      max_y,
      sea_level,
      heights,
      temperatures,
      moistures,
      vegetation,
      biomes,
      materials,
    };
  },

  async applyAreaOp(worldId: string, op: AreaOperationRequest): Promise<{ modified_tiles: number }> {
    return jsonFetch(apiUrl(`/worlds/${worldId}/area-op`), {
      method: 'POST',
      body: JSON.stringify(op),
    });
  },

  async applyBrush(worldId: string, stroke: BrushStrokeRequest): Promise<{ modified_tiles: number }> {
    return jsonFetch(apiUrl(`/worlds/${worldId}/brush`), {
      method: 'POST',
      body: JSON.stringify(stroke),
    });
  },

  async undo(worldId: string): Promise<{ changed: boolean }> {
    return jsonFetch(apiUrl(`/worlds/${worldId}/undo`), { method: 'POST' });
  },

  async redo(worldId: string): Promise<{ changed: boolean }> {
    return jsonFetch(apiUrl(`/worlds/${worldId}/redo`), { method: 'POST' });
  },

  async startExport(
    worldId: string,
    req: {
      min_x: number;
      min_z: number;
      max_x: number;
      max_z: number;
      include_vegetation: boolean;
      include_datapack: boolean;
      underground?: UndergroundConfig;
    }
  ): Promise<ExportJobStatus> {
    return jsonFetch(apiUrl(`/worlds/${worldId}/export`), {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async getExportStatus(jobId: string): Promise<ExportJobStatus> {
    const status = await jsonFetch<ExportJobStatus>(apiUrl(`/exports/${jobId}`));
    if (status.download_url?.startsWith('/api/')) {
      return {
        ...status,
        download_url: `${import.meta.env.BASE_URL}${status.download_url.slice(1)}`,
      };
    }
    return status;
  },

  async getStorage(): Promise<StorageInfo> {
    return jsonFetch(apiUrl('/storage'));
  },

  async clearExports(): Promise<{ removed_count: number; freed_bytes: number }> {
    return jsonFetch(apiUrl('/exports'), { method: 'DELETE' });
  },

  async getExportManifest(
    worldId: string,
    req: {
      min_x: number;
      min_z: number;
      max_x: number;
      max_z: number;
      include_vegetation: boolean;
      include_datapack: boolean;
      underground?: UndergroundConfig;
    }
  ): Promise<ExportManifestResponse> {
    return jsonFetch(apiUrl(`/worlds/${worldId}/export/manifest`), {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async fetchExportRegion(
    worldId: string,
    req: {
      tx: number;
      tz: number;
      include_vegetation: boolean;
      underground?: UndergroundConfig;
    },
    signal?: AbortSignal
  ): Promise<ArrayBuffer> {
    const res = await fetch(apiUrl(`/worlds/${worldId}/export/region`), {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(req),
      signal,
    });
    if (!res.ok) {
      let msg = `HTTP ${res.status}`;
      try {
        const err = await res.json();
        if (err?.error) msg = err.error;
      } catch {
        // ignore
      }
      throw new Error(msg);
    }
    return res.arrayBuffer();
  },
};
