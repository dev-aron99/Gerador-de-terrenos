import React from 'react';
import { HelpCircle, Keyboard, X } from 'lucide-react';

interface ShortcutsModalProps {
  onClose: () => void;
}

const GROUPS = [
  {
    title: 'Visualização & Mapa Completo',
    items: [
      ['M ou Tab', 'Alternar entre 3D Local / Mapa 3D (50k) / Mapa 2D (50k)'],
      ['1 – 6', 'Camadas: Biomas, Relevo, Temperatura, Umidade, Vegetação, Inclinação'],
      ['F', 'Centralizar câmera no terreno ou área selecionada'],
      ['G', 'Mostrar/ocultar grade Wireframe 3D'],
      ['T', 'Mostrar/ocultar árvores 3D'],
    ],
  },
  {
    title: 'Mover o Mapa & Navegação',
    items: [
      ['Espaço + Arrastar', 'Mover / arrastar o mapa em qualquer modo (Câmera, Seleção ou Pincel)'],
      ['W A S D (+ Shift)', 'Voar pelo terreno 3D (Q/E sobem e descem)'],
      ['Botão Direito / Scroll', 'Orbitar câmera 3D e dar Zoom'],
      ['Duplo-clique (50k)', 'Nos modos Mapa 2D/3D (50k), entra direto em 3D Local naquele ponto'],
    ],
  },
  {
    title: 'Seleção, Ruído & Pincéis',
    items: [
      ['V', 'Modo Câmera / Navegação'],
      ['R / C / P', 'Seleção por Retângulo (R), Círculo (C) ou Polígono (P)'],
      ['B / K', 'Pincel 3D (B) / Aba Continentes (K)'],
      ['[  e  ]', 'Diminuir ou aumentar o raio do Pincel 3D'],
      ['Enter', 'Aplicar Ruído + Altura Máxima + Suavização na área selecionada'],
      ['Esc', 'Limpar seleção atual'],
      ['Ctrl+Z / Ctrl+Y', 'Desfazer / Refazer'],
    ],
  },
];

export const ShortcutsModal: React.FC<ShortcutsModalProps> = ({ onClose }) => {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
      <div className="w-full max-w-2xl rounded-xl border border-slate-700 bg-slate-900 shadow-2xl p-5 flex flex-col gap-4 max-h-[88vh] overflow-y-auto">
        <div className="flex items-center justify-between border-b border-slate-800 pb-3">
          <div className="flex items-center gap-2 text-base font-bold text-slate-100">
            <Keyboard className="w-5 h-5 text-cyan-400" />
            Guia Rápido & Atalhos do TerraForge MC 2.0
          </div>
          <button onClick={onClose} className="text-slate-400 hover:text-white">
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* 4-step workflow */}
        <div className="rounded-lg border border-cyan-500/30 bg-cyan-950/20 p-3.5 text-xs flex flex-col gap-2">
          <div className="font-semibold text-cyan-300 flex items-center gap-1.5">
            <HelpCircle className="w-4 h-4" /> Fluxo Recomendado (WorldPainter + TerreSculptor + Axiom)
          </div>
          <ol className="list-decimal list-inside space-y-1 text-slate-300">
            <li>
              <b>Defina seus Continentes</b> na aba <b className="text-amber-300">Continentes (K)</b>: escolha quantos continentes quer (ex.: 8), os tamanhos (P/M/G/GG) e clique em <b>Aplicar</b>.
            </li>
            <li>
              <b>Veja o Mapa Completo 50k</b> clicando em <b className="text-cyan-300">Mapa 2D (50k)</b> ou <b className="text-cyan-300">Mapa 3D (50k)</b> (ou tecla <kbd className="px-1 py-0.5 rounded bg-slate-800 border border-slate-700">M</kbd>). Dê <b>duplo-clique</b> em qualquer continente para entrar em <b>3D Local</b>.
            </li>
            <li>
              <b>Selecione uma Área & Moldagem Orgânica</b> (<kbd className="px-1 py-0.5 rounded bg-slate-800 border border-slate-700">R</kbd>/<kbd className="px-1 py-0.5 rounded bg-slate-800 border border-slate-700">C</kbd>): defina a <b>Altura Máxima</b>, escolha um <b>Preset Orgânico</b> (ou algoritmo Swiss/Ridged/Terrace) e aperte <kbd className="px-1 py-0.5 rounded bg-slate-800 border border-slate-700">Enter</kbd>.
            </li>
            <li>
              <b>Refine & Exporte</b> com os <b>Pincéis 3D (B)</b> e gere o pacote pronto para Minecraft 1.21+ em <b>Exportar .mca (.zip)</b>.
            </li>
          </ol>
        </div>

        <div className="grid grid-cols-1 gap-3 text-xs">
          {GROUPS.map((g) => (
            <div key={g.title} className="rounded-lg border border-slate-800 bg-slate-950/60 p-3">
              <div className="font-semibold text-slate-200 mb-2">{g.title}</div>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-x-4 gap-y-1.5">
                {g.items.map(([key, desc]) => (
                  <div key={key} className="flex items-start gap-2">
                    <kbd className="shrink-0 px-1.5 py-0.5 rounded bg-slate-800 border border-slate-700 font-mono text-[11px] text-cyan-300">
                      {key}
                    </kbd>
                    <span className="text-slate-300 leading-snug">{desc}</span>
                  </div>
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
