# TerraForge MC — WorldPainter 2.0 Studio (50k × 50k)

Editor 3D online em **Rust + React/Three.js** para criação de terrenos personalizados do **Minecraft Java 1.21+**, inspirado no **WorldPainter**, **TerreSculptor** e **Axiom**, projetado para rodar na sua VPS e suportar mapas de até **50.000 × 50.000 blocos**.

## Arquitetura para 50k × 50k

- **Motor Esparso em Tiles (`512 × 512`)**: Cada tile corresponde exatamente a **1 região Anvil (`.mca` = 32×32 chunks)**. Um mapa 50k × 50k possui ~9.604 regiões: regiões não editadas são calculadas proceduralmente sob demanda (zero uso de disco/RAM), e regiões editadas são persistidas comprimidas em `data/worlds/<id>/tiles/r.<tx>.<tz>.tforge`.
- **Fluxo de Seleção + Altura Máxima + Ruído + Suavização de Bordas**:
  1. Selecione uma área no terreno 3D (Retângulo, Círculo ou Polígono).
  2. Defina a **Altura Máxima da Terra Firme** (`Soft Knee`, `Hard Clamp` ou `Escalar Abaixo`).
  3. Aplique algoritmos de ruído (`Ridged`, `Simplex`, `Perlin`, `Billow`, `Voronoi`) com *Domain Warping* e modos de mistura.
  4. Suavize e harmonize as bordas com transformada de distância (SDF) e passes gaussianos para transição natural com o terreno ao redor.
- **Pincéis 3D em Tempo Real**: Elevar, Rebaixar, Nivelar, Suavizar, Erosão Térmica, Ruído 3D, Temperatura, Umidade, Vegetação, Bioma, Superfície e Água.
- **Biomas Minecraft**: Inclui planícies nevadas, bosque ancestral de bétulas, cavernas exuberantes e cavernas geladas, além de pintura e exportação de biomas como The End e Nether Wastes. As cavernas geladas usam o bioma vanilla `snowy_slopes` para manter compatibilidade com Minecraft sem datapacks extras.
- **Regras por Bioma**: Ajuste a escala e a intensidade do ruído de relevo, além da frequência, largura, profundidade e intensidade de escavação dos rios.
- **Exportador Minecraft Java 1.21+ (`.mca` + `level.dat` + Datapack + `.zip`)**: Gera regiões Anvil reais com estratificação geológica, biomas 3D, cavernas decoradas por clima, árvores procedurais maiores (incluindo árvores gigantes no bosque ancestral) e datapack opcional para limites de altura customizados (até `Y=1024`).

## Rodando Localmente (Desenvolvimento)

### 1. Backend (Rust)
```powershell
cd backend
cargo run --release
```
O backend escuta em `http://127.0.0.1:8080`.

### 2. Frontend (React + Three.js)
```powershell
cd frontend
npm run dev
```
Acesse `http://localhost:5173`.

## Deploy Online na VPS (Docker)

```bash
docker compose up -d --build
```
Acesse `http://IP_DA_SUA_VPS:8080/TerraForge/`. Os mundos e exports ficam salvos em `./data`.

O deploy do Compose compila o frontend com o caminho `/TerraForge/` e configura o backend para servir a aplicação e a API nesse prefixo. Para servir em outro caminho, ajuste `VITE_BASE_PATH` nos argumentos de build e `BASE_PATH` no ambiente do serviço.
