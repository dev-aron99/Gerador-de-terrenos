import React, { useState } from 'react';
import { BIOMES, BiomeGenerationRule, BiomeGenerationRules } from '../types';
import { RotateCcw, Save, Waves } from 'lucide-react';

interface BiomeRulesPanelProps {
  rules: BiomeGenerationRules;
  setRules: (rules: BiomeGenerationRules) => void;
  busy: boolean;
  onApply: (rules: BiomeGenerationRules) => Promise<void>;
}

const DEFAULT_RULE: BiomeGenerationRule = {
  noise_scale: 1200,
  noise_intensity: 0,
  river_frequency: 1,
  river_width: 1,
  river_depth: 1,
  river_intensity: 1,
};

const FORMABLE_BIOMES = BIOMES.filter(
  (biome) =>
    biome.id <= 25 ||
    biome.id === 28 ||
    biome.id === 30 ||
    biome.id === 31 ||
    biome.id === 34 ||
    biome.id === 35
);

export const BiomeRulesPanel: React.FC<BiomeRulesPanelProps> = ({
  rules,
  setRules,
  busy,
  onApply,
}) => {
  const [selectedBiomeId, setSelectedBiomeId] = useState(FORMABLE_BIOMES[5]?.id ?? 5);
  const ruleKey = String(selectedBiomeId);
  const currentRule = rules[ruleKey] ?? DEFAULT_RULE;
  const selectedBiome = BIOMES.find((biome) => biome.id === selectedBiomeId) ?? BIOMES[5];

  const updateRule = (field: keyof BiomeGenerationRule, value: number) => {
    setRules({
      ...rules,
      [ruleKey]: { ...currentRule, [field]: value },
    });
  };

  const resetRule = () => {
    const nextRules = { ...rules };
    delete nextRules[ruleKey];
    setRules(nextRules);
  };

  const slider = (
    field: keyof BiomeGenerationRule,
    label: string,
    min: number,
    max: number,
    step: number,
    suffix: string
  ) => (
    <label className="flex flex-col gap-1.5">
      <span className="flex items-center justify-between text-slate-300">
        <span>{label}</span>
        <span className="font-mono text-cyan-300">
          {currentRule[field].toFixed(field === 'noise_scale' || field === 'noise_intensity' ? 0 : 1)}
          {suffix}
        </span>
      </span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={currentRule[field]}
        onChange={(event) => updateRule(field, Number(event.target.value))}
        className="w-full accent-cyan-400"
      />
    </label>
  );

  return (
    <div className="flex flex-col gap-3 text-xs">
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3">
        <div className="mb-2 flex items-center gap-2 font-semibold text-amber-300">
          <Waves className="h-4 w-4" /> Regras de formação dos biomas
        </div>
        <p className="text-[11px] leading-relaxed text-slate-400">
          Ajuste o relevo procedural e os rios por bioma. Os valores atuam como multiplicadores
          dos rios definidos no continente.
        </p>
      </div>

      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3">
        <label className="flex flex-col gap-1.5 text-slate-300">
          <span>Bioma</span>
          <select
            value={selectedBiomeId}
            onChange={(event) => setSelectedBiomeId(Number(event.target.value))}
            className="rounded border border-slate-700 bg-slate-950 px-2 py-2 text-slate-100"
          >
            {FORMABLE_BIOMES.map((biome) => (
              <option key={biome.id} value={biome.id}>
                {biome.label}
              </option>
            ))}
          </select>
        </label>
        <div className="mt-2 flex items-center justify-between text-[10px] text-slate-500">
          <span style={{ color: `rgb(${selectedBiome.rgb.join(',')})` }}>
            {rules[ruleKey] ? 'Perfil personalizado' : 'Usando valores padrão'}
          </span>
          <button
            type="button"
            onClick={resetRule}
            disabled={!rules[ruleKey] || busy}
            className="flex items-center gap-1 rounded px-1.5 py-1 text-slate-400 hover:bg-slate-800 disabled:opacity-40"
          >
            <RotateCcw className="h-3 w-3" /> Restaurar
          </button>
        </div>
      </div>

      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-4">
        <div className="font-semibold text-violet-300">Ruído de relevo</div>
        {slider('noise_scale', 'Escala / frequência', 100, 8000, 100, ' blocos')}
        {slider('noise_intensity', 'Intensidade', 0, 64, 1, ' blocos')}
        <p className="text-[10px] leading-relaxed text-slate-500">
          Intensidade zero mantém o ruído específico do bioma desativado.
        </p>
      </div>

      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-4">
        <div className="font-semibold text-sky-300">Rios</div>
        {slider('river_frequency', 'Frequência', 0, 4, 0.1, '×')}
        {slider('river_width', 'Largura', 0, 4, 0.1, '×')}
        {slider('river_depth', 'Profundidade', 0, 4, 0.1, '×')}
        {slider('river_intensity', 'Intensidade da escavação', 0, 4, 0.1, '×')}
      </div>

      <div className="rounded-lg border border-amber-500/25 bg-amber-500/5 p-3 text-[10px] leading-relaxed text-amber-100/70">
        As regras são aplicadas às áreas procedurais e não regeneram tiles já editados.
      </div>

      <button
        type="button"
        disabled={busy}
        onClick={() => onApply(rules)}
        className="flex items-center justify-center gap-2 rounded-lg bg-emerald-600 px-3 py-2.5 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-50"
      >
        <Save className="h-3.5 w-3.5" /> Aplicar regras dos biomas
      </button>
    </div>
  );
};
