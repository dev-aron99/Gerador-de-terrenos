import React, { useState } from 'react';
import { Globe, X } from 'lucide-react';

interface NewWorldModalProps {
  onClose: () => void;
  onCreate: (payload: {
    name: string;
    seed: number;
    size_blocks: number;
    min_y: number;
    max_y: number;
    sea_level: number;
  }) => Promise<void>;
}

export const NewWorldModal: React.FC<NewWorldModalProps> = ({ onClose, onCreate }) => {
  const [name, setName] = useState('Reino Customizado 50k');
  const [seed, setSeed] = useState(Math.floor(Math.random() * 900000000) + 100000);
  const [sizeBlocks, setSizeBlocks] = useState(50000);
  const [minY, setMinY] = useState(-64);
  const [maxY, setMaxY] = useState(384);
  const [seaLevel, setSeaLevel] = useState(62);
  const [saving, setSaving] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await onCreate({
        name,
        seed,
        size_blocks: sizeBlocks,
        min_y: minY,
        max_y: maxY,
        sea_level: seaLevel,
      });
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-md rounded-xl border border-slate-700 bg-slate-900 shadow-2xl p-5 flex flex-col gap-4 text-xs"
      >
        <div className="flex items-center justify-between border-b border-slate-800 pb-3">
          <span className="text-base font-bold text-slate-100 flex items-center gap-2">
            <Globe className="w-5 h-5 text-cyan-400" /> Criar Novo Mundo (até 50k × 50k)
          </span>
          <button type="button" onClick={onClose} className="text-slate-400 hover:text-white">
            <X className="w-5 h-5" />
          </button>
        </div>

        <label className="flex flex-col gap-1">
          <span className="text-slate-400">Nome do Mundo</span>
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            required
            className="rounded bg-slate-950 border border-slate-700 px-3 py-2 text-slate-100"
          />
        </label>

        <div className="grid grid-cols-2 gap-3">
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Tamanho (Blocos)</span>
            <select
              value={sizeBlocks}
              onChange={(e) => setSizeBlocks(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-2 text-slate-100"
            >
              <option value={50000}>50.000 × 50.000 (50k)</option>
              <option value={25000}>25.000 × 25.000 (25k)</option>
              <option value={10000}>10.000 × 10.000 (10k)</option>
              <option value={4096}>4.096 × 4.096 (4k)</option>
            </select>
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Seed</span>
            <input
              type="number"
              value={seed}
              onChange={(e) => setSeed(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-2 font-mono text-slate-100"
            />
          </label>
        </div>

        <div className="grid grid-cols-3 gap-3">
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Min Y</span>
            <input
              type="number"
              value={minY}
              onChange={(e) => setMinY(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-2 font-mono text-slate-100"
            />
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Max Y (Datapack)</span>
            <input
              type="number"
              value={maxY}
              min={256}
              max={1024}
              step={16}
              onChange={(e) => setMaxY(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-2 font-mono text-slate-100"
            />
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Nível do Mar</span>
            <input
              type="number"
              value={seaLevel}
              onChange={(e) => setSeaLevel(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-2 font-mono text-slate-100"
            />
          </label>
        </div>

        <div className="flex justify-end gap-2 pt-2">
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700"
          >
            Cancelar
          </button>
          <button
            type="submit"
            disabled={saving}
            className="px-4 py-2 rounded-lg bg-cyan-600 hover:bg-cyan-500 text-white font-semibold"
          >
            {saving ? 'Criando...' : 'Criar Mundo'}
          </button>
        </div>
      </form>
    </div>
  );
};
