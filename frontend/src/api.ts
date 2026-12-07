import type {
  AreaOperationRequest,
  BrushStrokeRequest,
  ExportJobStatus,
  OverviewResponse,
  ViewportGridResponse,
  WorldConfig,
} from './types';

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

export const api = {
  async listWorlds(): Promise<WorldConfig[]> {
    const data = await jsonFetch<{ worlds: WorldConfig[] }>('/api/worlds');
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
    const data = await jsonFetch<{ world: WorldConfig }>('/api/worlds', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
    return data.world;
  },

  async getOverview(worldId: string, gridSize = 256): Promise<OverviewResponse> {
    return jsonFetch<OverviewResponse>(`/api/worlds/${worldId}/overview?grid_size=${gridSize}`);
  },

  async getViewport(
    worldId: string,
    centerX: number,
    centerZ: number,
    radius: number,
    step: number
  ): Promise<ViewportGridResponse> {
    const params = new URLSearchParams({
      center_x: String(Math.round(centerX)),
      center_z: String(Math.round(centerZ)),
      radius: String(Math.round(radius)),
      step: String(Math.max(1, Math.round(step))),
    });
    return jsonFetch<ViewportGridResponse>(`/api/worlds/${worldId}/viewport?${params}`);
  },

  async applyAreaOp(worldId: string, op: AreaOperationRequest): Promise<{ modified_tiles: number }> {
    return jsonFetch(`/api/worlds/${worldId}/area-op`, {
      method: 'POST',
      body: JSON.stringify(op),
    });
  },

  async applyBrush(worldId: string, stroke: BrushStrokeRequest): Promise<{ modified_tiles: number }> {
    return jsonFetch(`/api/worlds/${worldId}/brush`, {
      method: 'POST',
      body: JSON.stringify(stroke),
    });
  },

  async undo(worldId: string): Promise<{ changed: boolean }> {
    return jsonFetch(`/api/worlds/${worldId}/undo`, { method: 'POST' });
  },

  async redo(worldId: string): Promise<{ changed: boolean }> {
    return jsonFetch(`/api/worlds/${worldId}/redo`, { method: 'POST' });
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
    }
  ): Promise<ExportJobStatus> {
    return jsonFetch(`/api/worlds/${worldId}/export`, {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async getExportStatus(jobId: string): Promise<ExportJobStatus> {
    return jsonFetch(`/api/exports/${jobId}`);
  },
};
