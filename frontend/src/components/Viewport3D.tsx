import React, { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import {
  BIOMES,
  EditorMode,
  SelectionShape,
  ViewLayer,
  ViewportGridResponse,
} from '../types';

interface Viewport3DProps {
  grid: ViewportGridResponse | null;
  viewLayer: ViewLayer;
  editorMode: EditorMode;
  brushRadius: number;
  selection: SelectionShape | null;
  maxHeightPreview: number | null;
  showVegetation: boolean;
  verticalScale?: number;
  showWireframe?: boolean;
  isWorldView?: boolean;
  spacePanning?: boolean;
  focusTrigger?: number;
  onDiveToLocal?: (wx: number, wz: number) => void;
  onSelectionChange: (shape: SelectionShape) => void;
  onBrushStroke: (wx: number, wz: number, targetHeight: number) => void;
  onCursorMove?: (wx: number, wy: number, wz: number, biomeId: number) => void;
}

function colorForTemp(t: number): [number, number, number] {
  const norm = Math.max(0, Math.min(1, (t + 0.5) / 2.2));
  if (norm < 0.25) {
    const k = norm / 0.25;
    return [0.2 + 0.1 * k, 0.45 + 0.4 * k, 0.95];
  } else if (norm < 0.55) {
    const k = (norm - 0.25) / 0.3;
    return [0.3 + 0.5 * k, 0.85, 0.95 - 0.65 * k];
  } else if (norm < 0.8) {
    const k = (norm - 0.55) / 0.25;
    return [0.8 + 0.2 * k, 0.85 - 0.35 * k, 0.3 - 0.2 * k];
  } else {
    const k = (norm - 0.8) / 0.2;
    return [1.0, 0.5 - 0.35 * k, 0.1];
  }
}

function colorForElevation(h: number, minY: number, maxY: number, sea: number): [number, number, number] {
  if (h < sea) {
    const depth = Math.max(0, Math.min(1, (sea - h) / 40));
    return [0.06, 0.25 * (1 - depth * 0.7), 0.58 - depth * 0.25];
  }
  const t = Math.max(0, Math.min(1, (h - sea) / Math.max(40, maxY - sea)));
  if (t < 0.25) {
    const k = t / 0.25;
    return [0.22 + 0.25 * k, 0.62 + 0.15 * k, 0.25];
  } else if (t < 0.55) {
    const k = (t - 0.25) / 0.3;
    return [0.47 + 0.28 * k, 0.77 - 0.32 * k, 0.25 - 0.05 * k];
  } else if (t < 0.82) {
    const k = (t - 0.55) / 0.27;
    return [0.75 - 0.2 * k, 0.45 + 0.1 * k, 0.2 + 0.35 * k];
  } else {
    const k = (t - 0.82) / 0.18;
    return [0.55 + 0.43 * k, 0.55 + 0.43 * k, 0.55 + 0.45 * k];
  }
}

export const Viewport3D: React.FC<Viewport3DProps> = ({
  grid,
  viewLayer,
  editorMode,
  brushRadius,
  selection,
  maxHeightPreview,
  showVegetation,
  verticalScale = 1.0,
  showWireframe = false,
  isWorldView = false,
  spacePanning = false,
  focusTrigger = 0,
  onDiveToLocal,
  onSelectionChange,
  onBrushStroke,
  onCursorMove,
}) => {
  const containerRef = useRef<HTMLDivElement>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const terrainMeshRef = useRef<THREE.Mesh | null>(null);
  const waterMeshRef = useRef<THREE.Mesh | null>(null);
  const meshDimsRef = useRef<{ width: number; depth: number; step: number } | null>(null);
  const treeTrunkRef = useRef<THREE.InstancedMesh | null>(null);
  const treeCrownRef = useRef<THREE.InstancedMesh | null>(null);
  const treeTimerRef = useRef<number | null>(null);
  const lastHoverRef = useRef<{ x: number; y: number; z: number } | null>(null);
  const brushRingRef = useRef<THREE.LineLoop | null>(null);
  const selectionGroupRef = useRef<THREE.Group | null>(null);

  const gridRef = useRef<ViewportGridResponse | null>(grid);
  gridRef.current = grid;

  const propsRef = useRef({
    editorMode,
    brushRadius,
    selection,
    verticalScale,
    isWorldView,
    spacePanning,
    onDiveToLocal,
    onSelectionChange,
    onBrushStroke,
    onCursorMove,
  });
  propsRef.current = {
    editorMode,
    brushRadius,
    selection,
    verticalScale,
    isWorldView,
    spacePanning,
    onDiveToLocal,
    onSelectionChange,
    onBrushStroke,
    onCursorMove,
  };

  const dragStartRef = useRef<[number, number] | null>(null);
  const isPaintingRef = useRef(false);
  const lastStrokeTimeRef = useRef(0);
  const strokeTargetHeightRef = useRef<number | null>(null);
  const [hoverInfo, setHoverInfo] = useState<{ x: number; y: number; z: number } | null>(null);

  // Sample terrain render Y cleanly from current grid (accounting for verticalScale)
  const sampleHeightAt = (wx: number, wz: number): number => {
    const g = gridRef.current;
    if (!g) return 64;
    const gx = Math.max(0, Math.min(g.width - 1, Math.round((wx - g.origin_x) / g.step)));
    const gz = Math.max(0, Math.min(g.depth - 1, Math.round((wz - g.origin_z) / g.step)));
    const rawH = g.heights[gz * g.width + gx] ?? g.sea_level;
    return g.sea_level + (rawH - g.sea_level) * propsRef.current.verticalScale;
  };

  // Initialize Three.js scene once
  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color('#071122');
    scene.fog = new THREE.FogExp2('#071122', 0.00055);
    sceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(
      55,
      container.clientWidth / Math.max(1, container.clientHeight),
      1,
      8000
    );
    camera.position.set(0, 260, 340);
    cameraRef.current = camera;

    const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: 'high-performance' });
    renderer.setSize(container.clientWidth, container.clientHeight);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.08;
    container.appendChild(renderer.domElement);

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.08;
    controls.maxPolarAngle = Math.PI * 0.48;
    controls.minDistance = 20;
    controls.maxDistance = 3200;
    controls.target.set(0, 70, 0);
    controlsRef.current = controls;

    // Lighting
    const hemi = new THREE.HemisphereLight('#b9dcff', '#2a241b', 0.82);
    scene.add(hemi);

    const sun = new THREE.DirectionalLight('#fff2d6', 1.45);
    sun.position.set(420, 680, 310);
    scene.add(sun);

    const rim = new THREE.DirectionalLight('#5aa9ff', 0.35);
    rim.position.set(-400, 220, -350);
    scene.add(rim);

    // Brush Ring Gizmo
    const ringPts: THREE.Vector3[] = [];
    for (let i = 0; i < 48; i++) {
      const a = (i / 48) * Math.PI * 2;
      ringPts.push(new THREE.Vector3(Math.cos(a), 0, Math.sin(a)));
    }
    const ringGeo = new THREE.BufferGeometry().setFromPoints(ringPts);
    const ringMat = new THREE.LineBasicMaterial({ color: '#38bdf8', linewidth: 2 });
    const brushRing = new THREE.LineLoop(ringGeo, ringMat);
    brushRing.visible = false;
    scene.add(brushRing);
    brushRingRef.current = brushRing;

    // Selection Gizmo Group
    const selGroup = new THREE.Group();
    scene.add(selGroup);
    selectionGroupRef.current = selGroup;

    // Raycaster & Pointer Interactions
    const raycaster = new THREE.Raycaster();
    const pointer = new THREE.Vector2();

    const hitTerrain = (ev: PointerEvent): THREE.Vector3 | null => {
      const mesh = terrainMeshRef.current;
      if (!mesh) return null;
      const rect = renderer.domElement.getBoundingClientRect();
      pointer.x = ((ev.clientX - rect.left) / rect.width) * 2 - 1;
      pointer.y = -((ev.clientY - rect.top) / rect.height) * 2 + 1;
      raycaster.setFromCamera(pointer, camera);
      const hits = raycaster.intersectObject(mesh, false);
      return hits.length > 0 ? hits[0].point : null;
    };

    const onPointerMove = (ev: PointerEvent) => {
      const pt = hitTerrain(ev);
      if (!pt) {
        if (brushRingRef.current) brushRingRef.current.visible = false;
        return;
      }

      const rx = Math.round(pt.x);
      const ry = Math.round(pt.y);
      const rz = Math.round(pt.z);
      const prevH = lastHoverRef.current;
      if (!prevH || prevH.x !== rx || prevH.y !== ry || prevH.z !== rz) {
        lastHoverRef.current = { x: rx, y: ry, z: rz };
        setHoverInfo({ x: rx, y: ry, z: rz });
      }
      const g = gridRef.current;
      if (g && propsRef.current.onCursorMove) {
        const gx = Math.max(0, Math.min(g.width - 1, Math.round((pt.x - g.origin_x) / g.step)));
        const gz = Math.max(0, Math.min(g.depth - 1, Math.round((pt.z - g.origin_z) / g.step)));
        const b = g.biomes[gz * g.width + gx] ?? 5;
        propsRef.current.onCursorMove(pt.x, pt.y, pt.z, b);
      }

      const mode = propsRef.current.editorMode;
      if (brushRingRef.current) {
        if (mode === 'brush' && !propsRef.current.isWorldView && !propsRef.current.spacePanning) {
          brushRingRef.current.visible = true;
          const r = propsRef.current.brushRadius;
          const posAttr = brushRingRef.current.geometry.getAttribute('position') as THREE.BufferAttribute;
          for (let i = 0; i < 48; i++) {
            const a = (i / 48) * Math.PI * 2;
            const px = pt.x + Math.cos(a) * r;
            const pz = pt.z + Math.sin(a) * r;
            const py = sampleHeightAt(px, pz) + 1.2;
            posAttr.setXYZ(i, px, py, pz);
          }
          posAttr.needsUpdate = true;
        } else {
          brushRingRef.current.visible = false;
        }
      }

      if (isPaintingRef.current && mode === 'brush' && !propsRef.current.spacePanning && !propsRef.current.isWorldView) {
        const now = performance.now();
        if (now - lastStrokeTimeRef.current > 85) {
          lastStrokeTimeRef.current = now;
          const targetH = strokeTargetHeightRef.current ?? pt.y;
          propsRef.current.onBrushStroke(pt.x, pt.z, targetH);
        }
      }

      if (dragStartRef.current && (mode === 'select_rect' || mode === 'select_circle') && !propsRef.current.spacePanning) {
        const [sx, sz] = dragStartRef.current;
        if (mode === 'select_rect') {
          propsRef.current.onSelectionChange({
            type: 'rect',
            min_x: Math.round(Math.min(sx, pt.x)),
            min_z: Math.round(Math.min(sz, pt.z)),
            max_x: Math.round(Math.max(sx, pt.x)),
            max_z: Math.round(Math.max(sz, pt.z)),
          });
        } else {
          const rad = Math.max(10, Math.round(Math.hypot(pt.x - sx, pt.z - sz)));
          propsRef.current.onSelectionChange({
            type: 'circle',
            cx: Math.round(sx),
            cz: Math.round(sz),
            radius: rad,
          });
        }
      }
    };

    const onPointerDown = (ev: PointerEvent) => {
      if (ev.button !== 0 || propsRef.current.spacePanning) return;
      const mode = propsRef.current.editorMode;
      if (mode === 'navigate') return;
      if (propsRef.current.isWorldView && mode === 'brush') return;

      const pt = hitTerrain(ev);
      if (!pt) return;

      if (mode === 'brush') {
        isPaintingRef.current = true;
        strokeTargetHeightRef.current = pt.y;
        lastStrokeTimeRef.current = performance.now();
        propsRef.current.onBrushStroke(pt.x, pt.z, pt.y);
      } else if (mode === 'select_rect' || mode === 'select_circle') {
        dragStartRef.current = [pt.x, pt.z];
      } else if (mode === 'select_polygon') {
        const cur = propsRef.current.selection;
        const pts: [number, number][] =
          cur && cur.type === 'polygon' ? [...cur.points] : [];
        pts.push([Math.round(pt.x), Math.round(pt.z)]);
        propsRef.current.onSelectionChange({ type: 'polygon', points: pts });
      }
    };

    const onDblClick = (ev: MouseEvent) => {
      if (!propsRef.current.isWorldView || !propsRef.current.onDiveToLocal) return;
      const pt = hitTerrain(ev as unknown as PointerEvent);
      if (pt) {
        propsRef.current.onDiveToLocal(Math.round(pt.x), Math.round(pt.z));
      }
    };

    const onPointerUp = () => {
      isPaintingRef.current = false;
      dragStartRef.current = null;
      strokeTargetHeightRef.current = null;
    };

    renderer.domElement.addEventListener('pointermove', onPointerMove);
    renderer.domElement.addEventListener('pointerdown', onPointerDown);
    renderer.domElement.addEventListener('dblclick', onDblClick);
    window.addEventListener('pointerup', onPointerUp);

    // WASD flying navigation
    const keysDown = new Set<string>();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (
        document.activeElement?.tagName === 'INPUT' ||
        document.activeElement?.tagName === 'TEXTAREA' ||
        document.activeElement?.tagName === 'SELECT'
      ) {
        return;
      }
      keysDown.add(e.key.toLowerCase());
    };
    const onKeyUp = (e: KeyboardEvent) => {
      keysDown.delete(e.key.toLowerCase());
    };
    const onBlur = () => keysDown.clear();
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    window.addEventListener('blur', onBlur);

    const onResize = () => {
      if (!container) return;
      camera.aspect = container.clientWidth / Math.max(1, container.clientHeight);
      camera.updateProjectionMatrix();
      renderer.setSize(container.clientWidth, container.clientHeight);
    };
    window.addEventListener('resize', onResize);

    let animId = 0;
    const forward = new THREE.Vector3();
    const right = new THREE.Vector3();
    const animate = () => {
      animId = requestAnimationFrame(animate);

      if (keysDown.size > 0) {
        camera.getWorldDirection(forward);
        forward.y = 0;
        forward.normalize();
        right.crossVectors(forward, camera.up).normalize();
        const baseSpeed = propsRef.current.isWorldView ? 320.0 : 3.5;
        const speed = keysDown.has('shift') ? baseSpeed * 2.6 : baseSpeed;
        const move = new THREE.Vector3();
        if (keysDown.has('w')) move.addScaledVector(forward, speed);
        if (keysDown.has('s')) move.addScaledVector(forward, -speed);
        if (keysDown.has('d')) move.addScaledVector(right, speed);
        if (keysDown.has('a')) move.addScaledVector(right, -speed);
        if (keysDown.has('e')) move.y += speed * 0.8;
        if (keysDown.has('q')) move.y -= speed * 0.8;
        camera.position.add(move);
        controls.target.add(move);
      }

      controls.update();
      renderer.render(scene, camera);
    };
    animate();

    return () => {
      cancelAnimationFrame(animId);
      renderer.domElement.removeEventListener('pointermove', onPointerMove);
      renderer.domElement.removeEventListener('pointerdown', onPointerDown);
      renderer.domElement.removeEventListener('dblclick', onDblClick);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
      window.removeEventListener('blur', onBlur);
      window.removeEventListener('resize', onResize);
      controls.dispose();
      renderer.dispose();
      container.removeChild(renderer.domElement);
    };
  }, []);

  // Update OrbitControls buttons based on editorMode & spacePanning
  useEffect(() => {
    const controls = controlsRef.current;
    if (!controls) return;
    if (spacePanning) {
      controls.mouseButtons = {
        LEFT: THREE.MOUSE.PAN,
        MIDDLE: THREE.MOUSE.DOLLY,
        RIGHT: THREE.MOUSE.ROTATE,
      };
    } else if (editorMode === 'navigate' || (isWorldView && editorMode === 'brush')) {
      controls.mouseButtons = {
        LEFT: THREE.MOUSE.ROTATE,
        MIDDLE: THREE.MOUSE.DOLLY,
        RIGHT: THREE.MOUSE.PAN,
      };
    } else {
      controls.mouseButtons = {
        LEFT: -1 as unknown as THREE.MOUSE,
        MIDDLE: THREE.MOUSE.PAN,
        RIGHT: THREE.MOUSE.ROTATE,
      };
    }
  }, [editorMode, spacePanning, isWorldView]);

  // Adjust camera frustum, fog, and orbit limits when switching between Local 3D and Full 50k 3D
  const prevWorldViewRef = useRef<boolean>(isWorldView);
  const prevOriginRef = useRef<{ x: number; z: number } | null>(null);

  useEffect(() => {
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    const scene = sceneRef.current;
    if (!camera || !controls || !scene) return;

    if (isWorldView) {
      camera.near = 25;
      camera.far = 140000;
      camera.updateProjectionMatrix();
      controls.minDistance = 800;
      controls.maxDistance = 85000;
      scene.fog = new THREE.FogExp2('#071122', 0.000009);
    } else {
      camera.near = 1;
      camera.far = 8000;
      camera.updateProjectionMatrix();
      controls.minDistance = 20;
      controls.maxDistance = 3200;
      scene.fog = new THREE.FogExp2('#071122', 0.00055);
    }

    if (prevWorldViewRef.current !== isWorldView) {
      prevOriginRef.current = null;
      prevWorldViewRef.current = isWorldView;
    }
  }, [isWorldView]);

  // Center camera when grid origin shifts dramatically, mode switches, or user presses F
  useEffect(() => {
    if (!grid || !controlsRef.current || !cameraRef.current) return;
    const cx = grid.origin_x + ((grid.width - 1) * grid.step) / 2;
    const cz = grid.origin_z + ((grid.depth - 1) * grid.step) / 2;
    const prev = prevOriginRef.current;
    if (!prev || Math.hypot(cx - prev.x, cz - prev.z) > 150) {
      const span = grid.width * grid.step;
      const midH = grid.heights[Math.floor(grid.heights.length / 2)] ?? grid.sea_level;
      const targetY = grid.sea_level + (midH - grid.sea_level) * verticalScale;
      controlsRef.current.target.set(cx, targetY, cz);
      cameraRef.current.position.set(cx, targetY + span * (isWorldView ? 0.56 : 0.48), cz + span * (isWorldView ? 0.62 : 0.58));
      controlsRef.current.update();
      prevOriginRef.current = { x: cx, z: cz };
    }
  }, [grid, isWorldView, verticalScale]);

  useEffect(() => {
    if (focusTrigger === 0 || !grid || !controlsRef.current || !cameraRef.current) return;
    let cx = grid.origin_x + ((grid.width - 1) * grid.step) / 2;
    let cz = grid.origin_z + ((grid.depth - 1) * grid.step) / 2;
    let span = grid.width * grid.step;
    if (!isWorldView && selection) {
      if (selection.type === 'rect') {
        cx = (selection.min_x + selection.max_x) * 0.5;
        cz = (selection.min_z + selection.max_z) * 0.5;
        span = Math.max(120, Math.max(selection.max_x - selection.min_x, selection.max_z - selection.min_z) * 1.4);
      } else if (selection.type === 'circle') {
        cx = selection.cx;
        cz = selection.cz;
        span = Math.max(120, selection.radius * 2.6);
      }
    }
    const targetY = sampleHeightAt(cx, cz);
    controlsRef.current.target.set(cx, targetY, cz);
    cameraRef.current.position.set(cx, targetY + span * 0.52, cz + span * 0.6);
    controlsRef.current.update();
  }, [focusTrigger]);

  // Update terrain & water mesh in-place when dimensions match (fast 60fps updates)
  useEffect(() => {
    const scene = sceneRef.current;
    if (!scene || !grid) return;

    const { width, depth, step, origin_x, origin_z, heights, temperatures, moistures, vegetation, biomes } = grid;
    const count = width * depth;

    const canReuse =
      terrainMeshRef.current !== null &&
      meshDimsRef.current !== null &&
      meshDimsRef.current.width === width &&
      meshDimsRef.current.depth === depth;

    let positions: Float32Array;
    let colors: Float32Array;

    if (canReuse && terrainMeshRef.current) {
      const geo = terrainMeshRef.current.geometry;
      positions = (geo.getAttribute('position') as THREE.BufferAttribute).array as Float32Array;
      colors = (geo.getAttribute('color') as THREE.BufferAttribute).array as Float32Array;
    } else {
      positions = new Float32Array(count * 3);
      colors = new Float32Array(count * 3);
    }

    for (let gz = 0; gz < depth; gz++) {
      const wz = origin_z + gz * step;
      for (let gx = 0; gx < width; gx++) {
        const wx = origin_x + gx * step;
        const idx = gz * width + gx;
        const h = heights[idx];
        const renderH = grid.sea_level + (h - grid.sea_level) * verticalScale;
        positions[idx * 3] = wx;
        positions[idx * 3 + 1] = renderH;
        positions[idx * 3 + 2] = wz;

        let rgb: [number, number, number] = [0.5, 0.5, 0.5];
        if (viewLayer === 'biome') {
          const bId = biomes[idx];
          const b = BIOMES[bId] ?? BIOMES[5];
          rgb = [b.rgb[0] / 255, b.rgb[1] / 255, b.rgb[2] / 255];
          const hx0 = gx > 0 ? heights[idx - 1] : h;
          const hx1 = gx + 1 < width ? heights[idx + 1] : h;
          const hz0 = gz > 0 ? heights[idx - width] : h;
          const hz1 = gz + 1 < depth ? heights[idx + width] : h;
          const slope = Math.hypot((hx1 - hx0) / (2 * step), (hz1 - hz0) / (2 * step));
          if (slope > 1.0 && h > grid.sea_level + 2 && bId !== 29 && bId !== 30) {
            const rockBlend = Math.min(0.85, (slope - 1.0) * 0.7);
            rgb = [
              rgb[0] * (1 - rockBlend) + 0.44 * rockBlend,
              rgb[1] * (1 - rockBlend) + 0.46 * rockBlend,
              rgb[2] * (1 - rockBlend) + 0.49 * rockBlend,
            ];
          }
        } else if (viewLayer === 'elevation') {
          rgb = colorForElevation(h, grid.min_y, grid.max_y, grid.sea_level);
        } else if (viewLayer === 'temperature') {
          rgb = colorForTemp(temperatures[idx]);
        } else if (viewLayer === 'moisture') {
          const m = moistures[idx];
          rgb = [0.85 - m * 0.75, 0.72 - m * 0.15, 0.25 + m * 0.72];
        } else if (viewLayer === 'vegetation') {
          const v = vegetation[idx] / 255;
          rgb = [0.18 + (1 - v) * 0.35, 0.2 + v * 0.72, 0.14];
        } else if (viewLayer === 'slope') {
          const hx0 = gx > 0 ? heights[idx - 1] : h;
          const hx1 = gx + 1 < width ? heights[idx + 1] : h;
          const hz0 = gz > 0 ? heights[idx - width] : h;
          const hz1 = gz + 1 < depth ? heights[idx + width] : h;
          const slope = Math.min(1, Math.hypot((hx1 - hx0) / (2 * step), (hz1 - hz0) / (2 * step)) / 2.0);
          rgb = [0.15 + slope * 0.85, 0.75 - slope * 0.6, 0.25];
        }

        colors[idx * 3] = rgb[0];
        colors[idx * 3 + 1] = rgb[1];
        colors[idx * 3 + 2] = rgb[2];
      }
    }

    const spanX = (width - 1) * step;
    const spanZ = (depth - 1) * step;

    if (canReuse && terrainMeshRef.current && waterMeshRef.current) {
      const geo = terrainMeshRef.current.geometry;
      (geo.getAttribute('position') as THREE.BufferAttribute).needsUpdate = true;
      (geo.getAttribute('color') as THREE.BufferAttribute).needsUpdate = true;
      geo.computeVertexNormals();
      geo.computeBoundingSphere();

      const mat = terrainMeshRef.current.material as THREE.MeshStandardMaterial;
      const wantFlat = step <= 2;
      if (mat.flatShading !== wantFlat || mat.wireframe !== showWireframe) {
        mat.flatShading = wantFlat;
        mat.wireframe = showWireframe;
        mat.needsUpdate = true;
      }

      if (meshDimsRef.current?.step !== step) {
        waterMeshRef.current.geometry.dispose();
        const wGeo = new THREE.PlaneGeometry(spanX, spanZ, 1, 1);
        wGeo.rotateX(-Math.PI / 2);
        waterMeshRef.current.geometry = wGeo;
      }
      waterMeshRef.current.position.set(origin_x + spanX / 2, grid.sea_level, origin_z + spanZ / 2);
      meshDimsRef.current = { width, depth, step };
    } else {
      if (terrainMeshRef.current) {
        terrainMeshRef.current.geometry.dispose();
        (terrainMeshRef.current.material as THREE.Material).dispose();
        scene.remove(terrainMeshRef.current);
      }
      if (waterMeshRef.current) {
        waterMeshRef.current.geometry.dispose();
        (waterMeshRef.current.material as THREE.Material).dispose();
        scene.remove(waterMeshRef.current);
      }

      const indices = new Uint32Array((width - 1) * (depth - 1) * 6);
      let ptr = 0;
      for (let gz = 0; gz < depth - 1; gz++) {
        for (let gx = 0; gx < width - 1; gx++) {
          const a = gz * width + gx;
          const b = a + 1;
          const c = a + width;
          const d = c + 1;
          indices[ptr++] = a;
          indices[ptr++] = c;
          indices[ptr++] = b;
          indices[ptr++] = b;
          indices[ptr++] = c;
          indices[ptr++] = d;
        }
      }

      const geo = new THREE.BufferGeometry();
      geo.setAttribute('position', new THREE.BufferAttribute(positions, 3));
      geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
      geo.setIndex(new THREE.BufferAttribute(indices, 1));
      geo.computeVertexNormals();

      const mat = new THREE.MeshStandardMaterial({
        vertexColors: true,
        roughness: 0.88,
        metalness: 0.04,
        flatShading: step <= 2,
        wireframe: showWireframe,
      });

      const terrainMesh = new THREE.Mesh(geo, mat);
      scene.add(terrainMesh);
      terrainMeshRef.current = terrainMesh;

      const waterGeo = new THREE.PlaneGeometry(spanX, spanZ, 1, 1);
      waterGeo.rotateX(-Math.PI / 2);
      const waterMat = new THREE.MeshStandardMaterial({
        color: '#1d70b8',
        transparent: true,
        opacity: 0.66,
        roughness: 0.18,
        metalness: 0.25,
      });
      const waterMesh = new THREE.Mesh(waterGeo, waterMat);
      waterMesh.position.set(origin_x + spanX / 2, grid.sea_level, origin_z + spanZ / 2);
      scene.add(waterMesh);
      waterMeshRef.current = waterMesh;
      meshDimsRef.current = { width, depth, step };
    }

    // Debounce 3D Trees InstancedMesh rebuild during rapid brush strokes
    if (treeTimerRef.current !== null) {
      window.clearTimeout(treeTimerRef.current);
      treeTimerRef.current = null;
    }

    const rebuildTrees = () => {
      if (treeTrunkRef.current) {
        treeTrunkRef.current.geometry.dispose();
        (treeTrunkRef.current.material as THREE.Material).dispose();
        scene.remove(treeTrunkRef.current);
        treeTrunkRef.current = null;
      }
      if (treeCrownRef.current) {
        treeCrownRef.current.geometry.dispose();
        (treeCrownRef.current.material as THREE.Material).dispose();
        scene.remove(treeCrownRef.current);
        treeCrownRef.current = null;
      }

      if (!showVegetation || step > 8) return;

      const treePlacements: { x: number; y: number; z: number; scale: number; color: THREE.Color }[] = [];
      const stride = step <= 2 ? 4 : 2;
      for (let gz = 2; gz < depth - 2; gz += stride) {
        for (let gx = 2; gx < width - 2; gx += stride) {
          const idx = gz * width + gx;
          const h = heights[idx];
          const veg = vegetation[idx];
          if (h <= grid.sea_level + 1.5 || veg < 38) continue;

          const wx = origin_x + gx * step;
          const wz = origin_z + gz * step;
          const hash = Math.abs(Math.sin(wx * 12.9898 + wz * 78.233) * 43758.5453) % 1;
          if (hash > (veg / 255) * 0.26) continue;

          const bId = biomes[idx];
          let c = new THREE.Color('#2f7a32');
          if (bId === 11) c = new THREE.Color('#f49cc4');
          else if (bId === 9) c = new THREE.Color('#6db356');
          else if (bId === 12 || bId === 13 || bId === 14) c = new THREE.Color('#1f4e3d');
          else if (bId === 10) c = new THREE.Color('#214521');
          else if (bId === 18 || bId === 19) c = new THREE.Color('#279628');
          else if (bId === 16) c = new THREE.Color('#7b8a34');
          else if (bId === 31) c = new THREE.Color('#96a09a');

          treePlacements.push({
            x: wx,
            y: h,
            z: wz,
            scale: 0.75 + hash * 1.1,
            color: c,
          });
          if (treePlacements.length >= 2200) break;
        }
        if (treePlacements.length >= 2200) break;
      }

      if (treePlacements.length > 0) {
        const trunkGeo = new THREE.CylinderGeometry(0.45, 0.6, 4.0, 5);
        const trunkMat = new THREE.MeshStandardMaterial({ color: '#5c4028', roughness: 0.95 });
        const crownGeo = new THREE.ConeGeometry(2.4, 5.8, 6);
        const crownMat = new THREE.MeshStandardMaterial({ roughness: 0.85 });

        const trunks = new THREE.InstancedMesh(trunkGeo, trunkMat, treePlacements.length);
        const crowns = new THREE.InstancedMesh(crownGeo, crownMat, treePlacements.length);

        const dummy = new THREE.Object3D();
        treePlacements.forEach((t, i) => {
          dummy.position.set(t.x, t.y + 2.0 * t.scale, t.z);
          dummy.scale.set(t.scale, t.scale, t.scale);
          dummy.updateMatrix();
          trunks.setMatrixAt(i, dummy.matrix);

          dummy.position.set(t.x, t.y + 5.8 * t.scale, t.z);
          dummy.updateMatrix();
          crowns.setMatrixAt(i, dummy.matrix);
          crowns.setColorAt(i, t.color);
        });
        trunks.instanceMatrix.needsUpdate = true;
        crowns.instanceMatrix.needsUpdate = true;
        if (crowns.instanceColor) crowns.instanceColor.needsUpdate = true;

        scene.add(trunks);
        scene.add(crowns);
        treeTrunkRef.current = trunks;
        treeCrownRef.current = crowns;
      }
    };

    const delay = isPaintingRef.current ? 220 : 0;
    if (delay === 0) {
      rebuildTrees();
    } else {
      treeTimerRef.current = window.setTimeout(rebuildTrees, delay);
    }

    return () => {
      if (treeTimerRef.current !== null) {
        window.clearTimeout(treeTimerRef.current);
      }
    };
  }, [grid, viewLayer, showVegetation, verticalScale, showWireframe]);

  // Rebuild Selection Gizmo + Height Ceiling Preview
  useEffect(() => {
    const group = selectionGroupRef.current;
    if (!group) return;
    while (group.children.length > 0) {
      const child = group.children[0] as THREE.Object3D & { geometry?: THREE.BufferGeometry; material?: THREE.Material };
      if (child.geometry) child.geometry.dispose();
      if (child.material) child.material.dispose();
      group.remove(child);
    }
    if (!selection || !grid) return;

    const lineMat = new THREE.LineBasicMaterial({ color: '#22d3ee' });
    const ceilingMat = new THREE.MeshBasicMaterial({
      color: '#f59e0b',
      transparent: true,
      opacity: 0.18,
      side: THREE.DoubleSide,
      depthWrite: false,
    });

    const sampleY = (x: number, z: number) => sampleHeightAt(x, z) + 2.0;

    if (selection.type === 'rect') {
      const { min_x, min_z, max_x, max_z } = selection;
      const pts: THREE.Vector3[] = [];
      const steps = 24;
      for (let i = 0; i <= steps; i++) {
        const t = i / steps;
        const x = min_x + (max_x - min_x) * t;
        pts.push(new THREE.Vector3(x, sampleY(x, min_z), min_z));
      }
      for (let i = 0; i <= steps; i++) {
        const t = i / steps;
        const z = min_z + (max_z - min_z) * t;
        pts.push(new THREE.Vector3(max_x, sampleY(max_x, z), z));
      }
      for (let i = 0; i <= steps; i++) {
        const t = i / steps;
        const x = max_x - (max_x - min_x) * t;
        pts.push(new THREE.Vector3(x, sampleY(x, max_z), max_z));
      }
      for (let i = 0; i <= steps; i++) {
        const t = i / steps;
        const z = max_z - (max_z - min_z) * t;
        pts.push(new THREE.Vector3(min_x, sampleY(min_x, z), z));
      }
      group.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), lineMat));

      if (maxHeightPreview !== null) {
        const w = Math.max(1, max_x - min_x);
        const d = Math.max(1, max_z - min_z);
        const pGeo = new THREE.PlaneGeometry(w, d);
        pGeo.rotateX(-Math.PI / 2);
        const pMesh = new THREE.Mesh(pGeo, ceilingMat);
        pMesh.position.set((min_x + max_x) / 2, maxHeightPreview, (min_z + max_z) / 2);
        group.add(pMesh);
      }
    } else if (selection.type === 'circle') {
      const { cx, cz, radius } = selection;
      const pts: THREE.Vector3[] = [];
      for (let i = 0; i <= 64; i++) {
        const a = (i / 64) * Math.PI * 2;
        const x = cx + Math.cos(a) * radius;
        const z = cz + Math.sin(a) * radius;
        pts.push(new THREE.Vector3(x, sampleY(x, z), z));
      }
      group.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), lineMat));

      if (maxHeightPreview !== null) {
        const cGeo = new THREE.CircleGeometry(radius, 48);
        cGeo.rotateX(-Math.PI / 2);
        const cMesh = new THREE.Mesh(cGeo, ceilingMat);
        cMesh.position.set(cx, maxHeightPreview, cz);
        group.add(cMesh);
      }
    } else if (selection.type === 'polygon' && selection.points.length >= 2) {
      const pts: THREE.Vector3[] = selection.points.map(
        ([x, z]) => new THREE.Vector3(x, sampleY(x, z), z)
      );
      if (pts.length >= 3) pts.push(pts[0].clone());
      group.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), lineMat));
    }
  }, [selection, grid, maxHeightPreview]);

  const modeHint = spacePanning
    ? 'Modo Mover Mapa (Espaço): Arraste com o botão esquerdo para mover'
    : isWorldView
    ? 'Duplo-clique em qualquer lugar para abrir em 3D Local • Dir.: Orbitar • Espaço+Arrastar: Mover • WASD: Voar'
    : editorMode === 'navigate'
    ? 'Esq.: Orbitar • Dir. ou Espaço+Arrastar: Mover • WASD: Voar • F: Centralizar'
    : editorMode === 'brush'
    ? 'Clique/Arraste para esculpir • [ / ]: Raio • Espaço+Arrastar: Mover • Dir.: Orbitar'
    : editorMode === 'select_polygon'
    ? 'Clique para adicionar vértices • Enter: Aplicar • Esc: Limpar • Espaço+Arrastar: Mover'
    : 'Arraste no terreno para selecionar • Enter: Aplicar • Esc: Limpar • Espaço+Arrastar: Mover';

  return (
    <div className="relative w-full h-full">
      <div
        ref={containerRef}
        className={`w-full h-full ${spacePanning ? 'cursor-grab' : editorMode === 'navigate' ? 'cursor-grab' : 'cursor-crosshair'}`}
      />
      <div className="pointer-events-none absolute top-3 left-3 flex flex-wrap items-center gap-2 text-xs">
        <span className="rounded bg-slate-900/85 border border-slate-700/80 px-2.5 py-1 text-slate-200 backdrop-blur">
          {isWorldView ? <b>Mapa Completo 3D (50k)</b> : <b>3D Local</b>} • <b>WASD</b> Voar • <b>Espaço</b> Mover • <b>F</b> Focar
        </span>
        {hoverInfo && (
          <span className="rounded bg-slate-900/85 border border-cyan-500/40 px-2.5 py-1 font-mono text-cyan-300 backdrop-blur">
            X: {hoverInfo.x} &nbsp; Y: {hoverInfo.y} &nbsp; Z: {hoverInfo.z}
          </span>
        )}
      </div>
      <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 rounded-full bg-slate-900/90 border border-slate-700/80 px-3.5 py-1 text-[11px] text-slate-300 backdrop-blur whitespace-nowrap">
        {modeHint}
      </div>
    </div>
  );
};
