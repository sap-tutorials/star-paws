"""High-Poly Sculpted & UV-Textured Blender 5.3+ Model Generator (`SPMS v2`) for Star Paws.

Upgrades all 10 models to smooth/auto-creased higher-polygon meshes (3k–15k tris per hero asset)
mapped onto two crisp 1024x1024 4x4 PBR-lite texture atlases:
  Atlas 0 (hero_holiday_atlas.webp):   kasimir_pilot, sleigh_hull, gift_box, candy_cane
  Atlas 1 (cosmic_krampus_atlas.webp): krampus_raider, krampus_grappler, krampus_boss, asteroid, coal_mine, comet_core

Binary .spmesh v2 layout (little-endian, 4-byte aligned, zero-copy WebGL2 upload):
  Header (16 bytes): b"SPMS" | version:u32=2 | vertex_count:u32 | index_count:u32
  Vertices (vertex_count * 36 bytes):
    px:f32, py:f32, pz:f32, nx:f32, ny:f32, nz:f32, u:f32, v:f32,
    metallic:u8, roughness:u8, emissive:u8, ao:u8
  Indices (index_count * 4 bytes): u32 CCW triangles
"""

from __future__ import annotations

import math
import os
import random
import struct
from pathlib import Path

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

ROOT_DIR = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT_DIR / "site" / "static" / "assets" / "models"
TEX_DIR = ROOT_DIR / "site" / "static" / "assets" / "textures"
DOCS_DIR = Path(os.environ.get("STAR_PAWS_DOCS_DIR", str(Path.home() / "OneDrive - SAP SE" / "Documents")))
VITRUVIAN_BLEND = str(DOCS_DIR / "Kasimir_Vitruvian.blend")
HOLIDAY_BLEND = str(DOCS_DIR / "Kasimir_Holiday.blend")

# Hero Atlas (Atlas 0) tile (col, row) constants
H_FUR_GREY = (0, 0)
H_FUR_WHITE = (1, 0)
H_PINK = (2, 0)
H_IRIS = (3, 0)
H_SAP_BADGE = (0, 1)
H_HAT_RED = (1, 1)
H_SHERPA = (2, 1)
H_COLLAR = (3, 1)
H_SLEIGH_RED = (0, 2)
H_SLEIGH_IVORY = (1, 2)
H_GOLD = (2, 2)
H_SAP_PANEL = (3, 2)
H_GIFT_WRAP = (0, 3)
H_GOLD_RIBBON = (1, 3)
H_CANDY_SWIRL = (2, 3)
H_CYAN_GLOW = (3, 3)

# Cosmic Krampus Atlas (Atlas 1) tile (col, row) constants
K_OBSIDIAN = (0, 0)
K_CRIMSON = (1, 0)
K_HORN = (2, 0)
K_VIOLET = (3, 0)
K_ROCK = (0, 1)
K_ICE = (1, 1)
K_COAL_LAVA = (2, 1)
K_COMET_GLOW = (3, 1)
K_FIRE_GLOW = (0, 2)
K_GREEN_GLOW = (1, 2)
K_GUNMETAL = (2, 2)
K_DREAD_HULL = (3, 2)
K_RUBY_RIBBON = (0, 3)
K_BULB_RED = (1, 3)
K_BULB_GREEN = (2, 3)
K_BULB_GOLD = (3, 3)


def clamp_u8(x: float) -> int:
    return max(0, min(255, int(round(x * 255.0))))


ATLAS_PAD = 16.0 / 512.0  # Matches PAD_PX=16 (480px inner periodic region) in generate_textures.py


def tile_uv_from_01(tile: tuple[int, int], su: float, sv: float, pad: float = ATLAS_PAD) -> tuple[float, float]:
    """Map local (su, sv) in [0,1] into a padded 512x512 cell of a 4x4 2048x2048 atlas.
    Returns Blender UV (u, v_blender) where v_blender = 1.0 - v_webgl!
    """
    col, row = tile
    su_w = max(0.0, min(1.0, su))
    sv_w = max(0.0, min(1.0, sv))
    inner = 1.0 - 2.0 * pad
    u = (col + pad + su_w * inner) * 0.25
    v_webgl = (row + pad + sv_w * inner) * 0.25
    return (u, 1.0 - v_webgl)


def _fit_axis_01(vals: list[float]) -> list[float]:
    """Shift a face's raw UV coordinates into [0, 1] continuously with ZERO backward wrap jumps."""
    lo = min(vals)
    hi = max(vals)
    span = hi - lo
    if span <= 1e-6:
        f = lo - math.floor(lo)
        return [f for _ in vals]
    if span >= 1.0:
        return [(v - lo) / span for v in vals]
    base = math.floor(lo)
    if hi - base <= 1.0:
        return [v - base for v in vals]
    # Face straddles an integer boundary; place cleanly inside [0, 1] on the closer side
    mid_frac = ((lo + hi) * 0.5) - math.floor((lo + hi) * 0.5)
    if mid_frac < 0.5:
        return [v - lo for v in vals]
    return [1.0 - (hi - v) for v in vals]


def face_triplanar_uvs(face: bmesh.types.BMFace, scale: float = 0.45) -> list[tuple[float, float]]:
    """Compute continuous per-face triplanar UVs in [0, 1] without per-vertex wrap streaks."""
    n = face.normal
    anx, any_, anz = abs(n.x), abs(n.y), abs(n.z)
    raw_u: list[float] = []
    raw_v: list[float] = []
    for loop in face.loops:
        co = loop.vert.co
        if anz >= anx and anz >= any_:
            raw_u.append(co.x * scale)
            raw_v.append(co.y * scale)
        elif anx >= any_:
            raw_u.append(co.y * scale)
            raw_v.append(co.z * scale)
        else:
            raw_u.append(co.x * scale)
            raw_v.append(co.z * scale)
    return list(zip(_fit_axis_01(raw_u), _fit_axis_01(raw_v)))


def reset_workbench_collection(name: str = "StarPawsExport") -> bpy.types.Collection:
    if name in bpy.data.collections:
        col = bpy.data.collections[name]
        for obj in list(col.objects):
            bpy.data.objects.remove(obj, do_unlink=True)
    else:
        col = bpy.data.collections.new(name)
        bpy.context.scene.collection.children.link(col)
    if "Cube" in bpy.data.objects:
        bpy.data.objects["Cube"].hide_viewport = True
        bpy.data.objects["Cube"].hide_render = True
    return col


def make_textured_preview_mat(name: str, tex_path: Path) -> bpy.types.Material:
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out_node = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    tex_node = nt.nodes.new("ShaderNodeTexImage")

    img_name = tex_path.name
    if img_name in bpy.data.images:
        bpy.data.images[img_name].reload()
        img = bpy.data.images[img_name]
    else:
        img = bpy.data.images.load(str(tex_path))
    tex_node.image = img

    nt.links.new(tex_node.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.35
    nt.links.new(bsdf.outputs["BSDF"], out_node.inputs["Surface"])
    return mat


class HighPolyBuilder:
    """Constructs smooth/beveled high-detail meshes with UV tiles and PBR (metal, rough, emit, ao) attributes."""

    def __init__(self) -> None:
        self.bm = bmesh.new()
        self.uv_layer = self.bm.loops.layers.uv.new("UVMap")
        # Store (metallic, roughness, emissive, ao) in loop color layer "PBR"
        self.pbr_layer = self.bm.loops.layers.color.new("PBR")

    def _assign_surface(
        self,
        verts: list[bmesh.types.BMVert],
        tile: tuple[int, int],
        pbr: tuple[float, float, float, float],
        uv_scale: float = 0.45,
        bevel_width: float = 0.0,
        bevel_segments: int = 2,
    ) -> None:
        vset = set(verts)
        if bevel_width > 0.0:
            edges = [e for e in self.bm.edges if e.verts[0] in vset and e.verts[1] in vset]
            res = bmesh.ops.bevel(
                self.bm,
                geom=edges,
                offset=bevel_width,
                offset_type="OFFSET",
                segments=bevel_segments,
                profile=0.5,
                affect="EDGES",
            )
            for nv in res.get("verts", []):
                vset.add(nv)

        self.bm.normal_update()
        for f in self.bm.faces:
            if all(v in vset for v in f.verts):
                uvs = face_triplanar_uvs(f, uv_scale)
                for loop, (su, sv) in zip(f.loops, uvs):
                    loop[self.uv_layer].uv = tile_uv_from_01(tile, su, sv)
                    loop[self.pbr_layer] = pbr

    def add_beveled_box(
        self,
        size: tuple[float, float, float],
        center: tuple[float, float, float] = (0.0, 0.0, 0.0),
        rot_deg: tuple[float, float, float] = (0.0, 0.0, 0.0),
        tile: tuple[int, int] = H_SLEIGH_RED,
        pbr: tuple[float, float, float, float] = (0.25, 0.32, 0.0, 1.0),
        taper_front: float = 1.0,
        taper_z: float = 1.0,
        bevel: float = 0.035,
        uv_scale: float = 0.42,
        fit_face_uv: bool = True,
    ) -> None:
        res = bmesh.ops.create_cube(self.bm, size=1.0)
        verts = res["verts"]
        sx, sy, sz = size
        for v in verts:
            v.co.x *= sx
            v.co.y *= sy
            v.co.z *= sz
            if v.co.y < 0.0:
                v.co.x *= taper_front
                v.co.z *= taper_z

        vset = set(verts)
        if bevel > 0.0:
            edges = [e for e in self.bm.edges if e.verts[0] in vset and e.verts[1] in vset]
            bres = bmesh.ops.bevel(
                self.bm,
                geom=edges,
                offset=bevel,
                offset_type="OFFSET",
                segments=2,
                profile=0.5,
                affect="EDGES",
            )
            for nv in bres.get("verts", []):
                vset.add(nv)
        vset = {v for v in vset if v.is_valid}

        # Assign crisp 0..1 face-fitted UVs in local object space BEFORE rotating into place!
        # That way wing rondels, tail-fin chevrons, hazard stripes & panel borders align 1:1 with part edges!
        self.bm.normal_update()
        hx, hy, hz = max(sx * 0.5, 1e-4), max(sy * 0.5, 1e-4), max(sz * 0.5, 1e-4)
        for f in self.bm.faces:
            if all(v in vset for v in f.verts):
                fn = f.normal
                tri_uvs = None if fit_face_uv else face_triplanar_uvs(f, uv_scale)
                for idx_l, loop in enumerate(f.loops):
                    lco = loop.vert.co
                    if fit_face_uv:
                        anx, any_, anz = abs(fn.x), abs(fn.y), abs(fn.z)
                        if anz >= anx and anz >= any_:
                            # Top/Bottom face (wings, hull deck): -Y (front) -> top of tile (sv=0), +Y (rear) -> bottom (sv=1)
                            su = (lco.x / (2.0 * hx) + 0.5)
                            sv = (lco.y / (2.0 * hy) + 0.5)
                        elif anx >= any_:
                            # Left/Right side face (tail fin, Raider TIE wings, Grappler sides): -Y -> left, +Z -> top
                            su = (lco.y / (2.0 * hy) + 0.5)
                            sv = 1.0 - (lco.z / (2.0 * hz) + 0.5)
                        else:
                            # Front/Back face
                            su = (lco.x / (2.0 * hx) + 0.5)
                            sv = 1.0 - (lco.z / (2.0 * hz) + 0.5)
                        su = max(0.0, min(1.0, su))
                        sv = max(0.0, min(1.0, sv))
                    else:
                        su, sv = tri_uvs[idx_l]
                    loop[self.uv_layer].uv = tile_uv_from_01(tile, su, sv)
                    loop[self.pbr_layer] = pbr

        rot = Euler(tuple(math.radians(a) for a in rot_deg), "XYZ").to_matrix().to_4x4()
        mat = Matrix.Translation(Vector(center)) @ rot
        bmesh.ops.transform(self.bm, matrix=mat, verts=list(vset))

    def add_lofted_tube(
        self,
        stations: list[tuple[Vector, tuple[float, float], float]],
        radial_segs: int,
        tile: tuple[int, int],
        pbr: tuple[float, float, float, float],
        cap_ends: bool = True,
        v_repeats: float = 1.0,
        flank_stripe_uv: bool = False,
    ) -> None:
        """Lofts a smooth multi-station elliptical fuselage, horn, sleigh runner, or candy cane!

        Uses parallel transport (Bishop frame) to avoid twist kinks, outward CCW winding on
        both tube sides and caps, and smooth per-corner continuous UVs (zero per-quad pixelation!).
        """
        rings: list[list[bmesh.types.BMVert]] = []
        n_stat = len(stations)
        is_closed = (not cap_ends) and n_stat >= 3 and (stations[0][0] - stations[-1][0]).length < 1e-4

        prev_tang: Vector | None = None
        prev_side: Vector | None = None
        for idx, (c, (rx, rz), _) in enumerate(stations):
            if is_closed:
                p_prev = stations[(idx - 1) % (n_stat - 1)][0]
                p_next = stations[(idx + 1) % (n_stat - 1)][0]
            else:
                p_prev = stations[max(0, idx - 1)][0]
                p_next = stations[min(n_stat - 1, idx + 1)][0]
            tang = p_next - p_prev
            if tang.length_squared < 1e-8:
                tang = prev_tang if prev_tang is not None else Vector((0.0, 1.0, 0.0))
            else:
                tang.normalize()

            if prev_side is None or prev_tang is None:
                up_ref = Vector((0.0, 0.0, 1.0)) if abs(tang.z) < 0.92 else Vector((0.0, 1.0, 0.0))
                side = tang.cross(up_ref).normalized()
            else:
                side = prev_tang.rotation_difference(tang) @ prev_side
                side = side - tang * side.dot(tang)
                if side.length_squared < 1e-8:
                    up_ref = Vector((0.0, 0.0, 1.0)) if abs(tang.z) < 0.92 else Vector((0.0, 1.0, 0.0))
                    side = tang.cross(up_ref)
                side.normalize()
            up = side.cross(tang).normalized()
            prev_tang = tang
            prev_side = side

            ring: list[bmesh.types.BMVert] = []
            for s in range(radial_segs):
                theta = (s / radial_segs) * math.tau
                local_p = c + side * (math.cos(theta) * rx) + up * (math.sin(theta) * rz)
                ring.append(self.bm.verts.new(local_p))
            rings.append(ring)

        # Smooth per-corner UV helper along the tube (aligned to station segments so no quad crosses an integer seam!)
        n_segs = max(1, n_stat - 1)
        reps = max(1, int(round(v_repeats)))

        def station_v_interval(i_seg: int) -> tuple[float, float]:
            va = (i_seg / n_segs) * reps
            vb = ((i_seg + 1) / n_segs) * reps
            base = math.floor(va + 1e-7)
            v0 = va - base
            v1 = vb - base
            if v1 > 1.0 + 1e-6:
                span = vb - va
                if (1.0 - v0) >= (v1 - 1.0):
                    return (max(0.0, 1.0 - span), 1.0)
                return (0.0, min(1.0, span))
            return (max(0.0, min(1.0, v0)), max(0.0, min(1.0, v1)))

        # Outward CCW side quads: (r0[s], r1[s], r1[ns], r0[ns]) -> normal = +tang x +up = +side (OUTWARD!)
        side_faces: list[tuple[bmesh.types.BMFace, int, int]] = []
        for i in range(n_stat - 1):
            r0, r1 = rings[i], rings[i + 1]
            for s in range(radial_segs):
                ns = (s + 1) % radial_segs
                try:
                    f = self.bm.faces.new((r0[s], r1[s], r1[ns], r0[ns]))
                    side_faces.append((f, i, s))
                except ValueError:
                    pass

        # Outward CCW end caps: start cap points -tang, end cap points +tang
        cap_faces: list[tuple[bmesh.types.BMFace, int, bool]] = []
        if cap_ends and n_stat >= 2:
            for end_idx, is_start in ((0, True), (n_stat - 1, False)):
                c = stations[end_idx][0]
                cv = self.bm.verts.new(c)
                ring = rings[end_idx]
                for s in range(radial_segs):
                    ns = (s + 1) % radial_segs
                    verts_tri = (ring[s], ring[ns], cv) if is_start else (ring[ns], ring[s], cv)
                    try:
                        f = self.bm.faces.new(verts_tri)
                        cap_faces.append((f, s, is_start))
                    except ValueError:
                        pass

        self.bm.normal_update()
        for f, i_stat, s_seg in side_faces:
            v0, v1 = station_v_interval(i_stat)
            if flank_stripe_uv:
                # Fuselage livery mode: nose-to-tail maps along U, circumference maps V cleanly
                # so the horizontal gold racing stripe (V=0.5) runs smoothly along BOTH flanks!
                th0 = (s_seg / radial_segs) * math.tau
                th1 = ((s_seg + 1) / radial_segs) * math.tau
                fv0 = 0.5 - 0.5 * math.sin(th0)
                fv1 = 0.5 - 0.5 * math.sin(th1)
                corner_uvs = [(v0, fv0), (v1, fv0), (v1, fv1), (v0, fv1)]
            else:
                u0 = s_seg / radial_segs
                u1 = (s_seg + 1) / radial_segs
                corner_uvs = [(u0, v0), (u0, v1), (u1, v1), (u1, v0)]
            for loop, (su, sv) in zip(f.loops, corner_uvs):
                loop[self.uv_layer].uv = tile_uv_from_01(tile, su, sv)
                loop[self.pbr_layer] = pbr

        for f, s_seg, is_start in cap_faces:
            th0 = (s_seg / radial_segs) * math.tau
            th1 = ((s_seg + 1) / radial_segs) * math.tau
            c0 = (0.5 + 0.28 * math.cos(th0), 0.5 + 0.28 * math.sin(th0))
            c1 = (0.5 + 0.28 * math.cos(th1), 0.5 + 0.28 * math.sin(th1))
            cc = (0.5, 0.5)
            cap_uvs = [c0, c1, cc] if is_start else [c1, c0, cc]
            for loop, (su, sv) in zip(f.loops, cap_uvs):
                loop[self.uv_layer].uv = tile_uv_from_01(tile, su, sv)
                loop[self.pbr_layer] = pbr

    def add_cyl(
        self,
        segments: int,
        r1: float,
        r2: float,
        depth: float,
        center: tuple[float, float, float] = (0.0, 0.0, 0.0),
        rot_deg: tuple[float, float, float] = (0.0, 0.0, 0.0),
        tile: tuple[int, int] = K_GUNMETAL,
        pbr: tuple[float, float, float, float] = (0.7, 0.28, 0.0, 1.0),
        uv_scale: float = 0.6,
    ) -> None:
        res = bmesh.ops.create_cone(
            self.bm,
            cap_ends=True,
            cap_tris=True,
            segments=segments,
            radius1=r1,
            radius2=r2,
            depth=depth,
        )
        verts = res["verts"]
        vset = set(verts)

        # Assign smooth local cylindrical UVs BEFORE rotating/translating into world space!
        self.bm.normal_update()
        inv_depth = 1.0 / max(depth, 1e-4)
        max_r = max(r1, r2, 1e-4)
        for f in self.bm.faces:
            if not all(v in vset for v in f.verts):
                continue
            fn = f.normal
            if abs(fn.z) > 0.72:
                # Top or bottom cap: clean radial disc projection
                for loop in f.loops:
                    co = loop.vert.co
                    su = 0.5 + (co.x / max_r) * 0.38
                    sv = 0.5 + (co.y / max_r) * 0.38
                    loop[self.uv_layer].uv = tile_uv_from_01(tile, su, sv)
                    loop[self.pbr_layer] = pbr
            else:
                # Cylindrical wall: unwrap angles continuously per face so seam quad goes u0 -> 1.0!
                raw_u: list[float] = []
                raw_v: list[float] = []
                for loop in f.loops:
                    co = loop.vert.co
                    ang = math.atan2(co.y, co.x)
                    if ang < 0.0:
                        ang += math.tau
                    raw_u.append(ang / math.tau)
                    raw_v.append(max(0.0, min(1.0, co.z * inv_depth + 0.5)))
                if max(raw_u) - min(raw_u) > 0.5:
                    raw_u = [u + 1.0 if u < 0.5 else u for u in raw_u]
                for loop, su, sv in zip(f.loops, raw_u, raw_v):
                    loop[self.uv_layer].uv = tile_uv_from_01(tile, su, sv)
                    loop[self.pbr_layer] = pbr

        rot = Euler(tuple(math.radians(a) for a in rot_deg), "XYZ").to_matrix().to_4x4()
        mat = Matrix.Translation(Vector(center)) @ rot
        bmesh.ops.transform(self.bm, matrix=mat, verts=verts)

    def add_sculpt_sphere(
        self,
        subdivisions: int,
        radius: float,
        scale: tuple[float, float, float] = (1.0, 1.0, 1.0),
        center: tuple[float, float, float] = (0.0, 0.0, 0.0),
        tile: tuple[int, int] = K_ROCK,
        pbr: tuple[float, float, float, float] = (0.05, 0.78, 0.0, 1.0),
        crater_sculpt: bool = False,
        jitter: float = 0.0,
        seed: int = 1,
        uv_scale: float = 0.55,
    ) -> None:
        res = bmesh.ops.create_icosphere(self.bm, subdivisions=subdivisions, radius=radius)
        verts = res["verts"]
        rng = random.Random(seed)
        craters = [
            (Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(-1, 1))).normalized(), rng.uniform(0.28, 0.58))
            for _ in range(10)
        ] if crater_sculpt else []

        vset = set(verts)
        ao_per_vert: dict[bmesh.types.BMVert, float] = {}
        for v in verts:
            dir_n = v.co.normalized() if v.co.length_squared > 1e-8 else Vector((0, 0, 1))
            disp = 1.0
            ao = pbr[3]
            if jitter > 0.0:
                wave = (
                    math.sin(dir_n.x * 4.3 + seed) * 0.45
                    + math.cos(dir_n.y * 5.1 - seed * 0.7) * 0.35
                    + math.sin(dir_n.z * 6.7 + dir_n.x * 3.1) * 0.20
                )
                disp += wave * jitter
            for c_dir, c_ang in craters:
                ang = dir_n.angle(c_dir, 99.0)
                if ang < c_ang:
                    u = ang / c_ang
                    if u < 0.78:
                        depth = (1.0 - (u / 0.78) ** 2) * 0.24
                        disp -= depth
                        ao = max(0.32, ao - depth * 2.1)
                    else:
                        disp += (1.0 - abs(u - 0.89) / 0.11) * 0.06
            v.co = dir_n * (radius * disp)
            v.co.x *= scale[0]
            v.co.y *= scale[1]
            v.co.z *= scale[2]
            v.co += Vector(center)
            ao_per_vert[v] = ao

        self.bm.normal_update()
        for f in self.bm.faces:
            if all(v in vset for v in f.verts):
                uvs = face_triplanar_uvs(f, uv_scale)
                for loop, (su, sv) in zip(f.loops, uvs):
                    loop[self.uv_layer].uv = tile_uv_from_01(tile, su, sv)
                    vao = ao_per_vert.get(loop.vert, pbr[3])
                    loop[self.pbr_layer] = (pbr[0], pbr[1], pbr[2], vao)

    def to_object(
        self,
        name: str,
        col: bpy.types.Collection,
        preview_pos: tuple[float, float, float],
        atlas_tex: Path,
    ) -> bpy.types.Object:
        bmesh.ops.triangulate(self.bm, faces=self.bm.faces[:])
        self.bm.normal_update()
        mesh = bpy.data.meshes.new(f"{name}_Mesh")
        self.bm.to_mesh(mesh)
        self.bm.free()

        for poly in mesh.polygons:
            poly.use_smooth = True

        obj = bpy.data.objects.new(name, mesh)
        obj.location = Vector(preview_pos)
        obj.data.materials.append(make_textured_preview_mat(f"Mat_{atlas_tex.stem}", atlas_tex))
        col.objects.link(obj)
        return obj


def write_spmesh_v2(mesh: bpy.types.Mesh, out_path: Path, crease_deg: float = 46.0) -> tuple[int, int, int]:
    """Export mesh in SPMS v2 (36-byte stride + u32 indices) with auto-creased smooth normals & cavity AO."""
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.normal_update()

    uv_layer = bm.loops.layers.uv.get("UVMap") or bm.loops.layers.uv.active
    pbr_layer = bm.loops.layers.color.get("PBR") or bm.loops.layers.color.active

    cos_thresh = math.cos(math.radians(crease_deg))

    # Pre-compute cavity AO from local vertex concavity so crevices & panel joins have rich depth!
    vert_cavity: dict[bmesh.types.BMVert, float] = {}
    for v in bm.verts:
        if not v.link_edges or v.normal.length_squared < 1e-8:
            vert_cavity[v] = 1.0
            continue
        avg_nb = Vector((0.0, 0.0, 0.0))
        for e in v.link_edges:
            avg_nb += e.other_vert(v).co - v.co
        avg_nb /= len(v.link_edges)
        # Positive dot with vertex normal means neighbors bend above this vertex (concave crease!)
        concavity = avg_nb.dot(v.normal)
        ao = max(0.42, min(1.0, 1.0 - max(0.0, concavity * 2.2)))
        vert_cavity[v] = ao

    vert_map: dict[tuple[int, ...], int] = {}
    vert_blob = bytearray()
    idx_blob = bytearray()

    for face in bm.faces:
        fn = face.normal
        tri_indices: list[int] = []
        for loop in face.loops:
            v = loop.vert
            # Angle-weighted auto-smooth normal across linked faces within crease_deg!
            acc_n = Vector((0.0, 0.0, 0.0))
            for lf in v.link_faces:
                if lf.normal.dot(fn) >= cos_thresh:
                    acc_n += lf.normal * max(lf.calc_area(), 1e-6)
            if acc_n.length_squared < 1e-10:
                acc_n = fn if fn.length_squared > 1e-10 else Vector((0.0, 0.0, 1.0))
            else:
                acc_n.normalize()

            co = v.co
            # Proper det=+1 basis transform from Blender (-Y fwd, +Z up) -> WebGL (-Z fwd, +Y up, +X right)
            gx, gy, gz = -co.x, co.z, co.y
            gnx, gny, gnz = -acc_n.x, acc_n.z, acc_n.y

            if uv_layer is not None:
                buv = loop[uv_layer].uv
                gu, gv = float(buv.x), float(1.0 - buv.y)
            else:
                gu, gv = 0.125, 0.125

            if pbr_layer is not None:
                p = loop[pbr_layer]
                metal = clamp_u8(p[0])
                rough = clamp_u8(p[1])
                emit = clamp_u8(p[2])
                ao = clamp_u8(p[3] * vert_cavity.get(v, 1.0))
            else:
                metal, rough, emit, ao = 30, 140, 0, clamp_u8(vert_cavity.get(v, 1.0))

            key = (
                round(gx * 4096),
                round(gy * 4096),
                round(gz * 4096),
                round(gnx * 1024),
                round(gny * 1024),
                round(gnz * 1024),
                round(gu * 4096),
                round(gv * 4096),
                metal,
                rough,
                emit,
                ao,
            )
            idx = vert_map.get(key)
            if idx is None:
                idx = len(vert_map)
                vert_map[key] = idx
                vert_blob.extend(
                    struct.pack("<8f4B", gx, gy, gz, gnx, gny, gnz, gu, gv, metal, rough, emit, ao)
                )
            tri_indices.append(idx)

        idx_blob.extend(struct.pack("<3I", tri_indices[0], tri_indices[1], tri_indices[2]))

    bm.free()
    vcount = len(vert_map)
    icount = len(idx_blob) // 4
    header = struct.pack("<4s3I", b"SPMS", 2, vcount, icount)
    payload = header + vert_blob + idx_blob
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(payload)
    return vcount, icount // 3, len(payload)


def build_kasimir_pilot(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """High-detail smooth 3D Kasimir Pilot (~12,500 tris) with directional tabby fur UVs,
    radial glossy blue irises, velvet Santa Hat, sherpa cuff, studded leather collar & crisp SAP badge!
    """
    vit_names = [
        "Kasimir",
        "Kasimir_Head_Rig",
        "Kasimir_Eye_Rig_L",
        "Kasimir_Eye_Rig_R",
        "Kasimir_Head",
        "Kasimir_Nose",
        "Kasimir_EarTufts",
        "Kasimir_CheekTufts",
        "Kasimir_Collar",
        "Kasimir_Collar_Studs",
        "Kasimir_Tag_Loop",
        "Kasimir_SAP_Frame",
        "Kasimir_SAP_Plate",
        "Kasimir_Sclera_L",
        "Kasimir_Sclera_R",
        "Kasimir_Iris_L",
        "Kasimir_Iris_R",
        "Kasimir_Pupil_L",
        "Kasimir_Pupil_R",
        "Kasimir_UpperLid_L",
        "Kasimir_UpperLid_R",
    ]
    with bpy.data.libraries.load(VITRUVIAN_BLEND, link=False) as (df, dt):
        dt.objects = [n for n in vit_names if n in df.objects]
    loaded_vit = [o for o in dt.objects if o is not None]

    hat_names = ["Santa_Hat_Cuff", "Santa_Hat_Cone", "Santa_Hat_Pom"]
    with bpy.data.libraries.load(HOLIDAY_BLEND, link=False) as (df2, dt2):
        dt2.objects = [n for n in hat_names if n in df2.objects]
    loaded_hat = [o for o in dt2.objects if o is not None]

    temp_col = bpy.data.collections.new("TempKasimirLoad")
    bpy.context.scene.collection.children.link(temp_col)
    for o in loaded_vit + loaded_hat:
        temp_col.objects.link(o)

    head_rig = next((o for o in loaded_vit if o.name.startswith("Kasimir_Head_Rig")), None)
    hat_cuff = next((o for o in loaded_hat if o.name.startswith("Santa_Hat_Cuff")), None)
    if head_rig and hat_cuff:
        hat_cuff.parent = head_rig

    # Keep SUBSURF level 1 active on Santa Hat for silky organic curves, disable on dense fur tufts
    for o in loaded_vit + loaded_hat:
        is_hat = o.name.startswith("Santa_Hat")
        for mod in o.modifiers:
            if mod.type == "SUBSURF":
                mod.show_viewport = is_hat
                mod.levels = 1 if is_hat else 0
        if "Kasimir_SAP_Frame" in o.name:
            o.location.y -= 0.072

    head_obj = next(o for o in loaded_vit if o.name.startswith("Kasimir_Head") and o.type == "MESH")
    # Higher-poly smooth sculpt preservation (~6,200 smooth tris on head alone!)
    dec = head_obj.modifiers.new(name="HighPolyGameDec", type="DECIMATE")
    dec.ratio = 0.11

    bpy.context.view_layer.update()
    depsgraph = bpy.context.evaluated_depsgraph_get()
    head_mw_inv = head_obj.matrix_world.inverted()

    hb = HighPolyBuilder()
    uv_layer = hb.uv_layer
    pbr_layer = hb.pbr_layer

    all_parts = loaded_vit + loaded_hat
    for o in all_parts:
        if o.type != "MESH":
            continue
        eval_obj = o.evaluated_get(depsgraph)
        try:
            temp_mesh = bpy.data.meshes.new_from_object(eval_obj)
        except RuntimeError:
            continue

        mw = o.matrix_world.copy()
        part_bm = bmesh.new()
        part_bm.from_mesh(temp_mesh)
        bmesh.ops.transform(part_bm, matrix=mw, verts=part_bm.verts)
        part_bm.normal_update()

        bname = o.name.split(".")[0]
        # Strip any pre-existing UV or color layers so our new UVMap & PBR layers are unambiguous!
        while part_bm.loops.layers.uv:
            part_bm.loops.layers.uv.remove(part_bm.loops.layers.uv[0])
        while part_bm.loops.layers.color:
            part_bm.loops.layers.color.remove(part_bm.loops.layers.color[0])
        p_uv = part_bm.loops.layers.uv.new("UVMap")
        p_pbr = part_bm.loops.layers.color.new("PBR")

        # Bounding box of part for clean 1:1 planar UVs on Irises and SAP Plate!
        xs = [v.co.x for v in part_bm.verts] or [0.0]
        zs = [v.co.z for v in part_bm.verts] or [0.0]
        min_x, max_x = min(xs), max(xs)
        min_z, max_z = min(zs), max(zs)
        span_x = max(max_x - min_x, 1e-4)
        span_z = max(max_z - min_z, 1e-4)

        for f in part_bm.faces:
            # Determine tile per face (centroid) so triangles NEVER stretch UVs across different atlas tiles!
            tri_uvs = face_triplanar_uvs(f, 3.6)
            tile = H_FUR_GREY
            pbr = (0.02, 0.72, 0.0, 1.0)
            if bname == "Kasimir_Head":
                lco = head_mw_inv @ f.calc_center_median()
                ax = abs(lco.x)
                in_muzzle = (lco.y < -0.045) and (lco.z < -0.01) and (ax < 0.145 - lco.z * 0.25)
                in_blaze = (lco.y < -0.06) and (-0.02 <= lco.z <= 0.145) and (ax < max(0.018, 0.058 - (lco.z + 0.01) * 0.23))
                in_inner_ear = (lco.z > 0.145) and (lco.y < -0.015) and (0.048 < ax < 0.145)
                if in_inner_ear:
                    tile, pbr = H_PINK, (0.0, 0.55, 0.0, 0.92)
                elif in_muzzle or in_blaze:
                    tile, pbr = H_FUR_WHITE, (0.02, 0.68, 0.02, 1.0)
                else:
                    tile, pbr = H_FUR_GREY, (0.04, 0.70, 0.0, 1.0)
            elif bname == "Kasimir_CheekTufts":
                tile, pbr = H_FUR_WHITE, (0.02, 0.72, 0.0, 0.96)
            elif bname == "Kasimir_EarTufts":
                tile, pbr = H_FUR_GREY, (0.02, 0.72, 0.0, 0.96)
            elif bname == "Kasimir_Nose":
                tile, pbr = H_PINK, (0.05, 0.28, 0.02, 1.0)
            elif "Sclera" in bname:
                tile, pbr = H_FUR_WHITE, (0.05, 0.12, 0.08, 1.0)
            elif "UpperLid" in bname:
                tile, pbr = H_COLLAR, (0.05, 0.45, 0.0, 0.85)
            elif bname == "Kasimir_Collar":
                tile, pbr = H_COLLAR, (0.25, 0.36, 0.0, 0.95)
            elif bname in ("Kasimir_Collar_Studs", "Kasimir_Tag_Loop"):
                tile, pbr = H_SLEIGH_IVORY, (0.92, 0.18, 0.05, 1.0)
            elif bname == "Kasimir_SAP_Frame":
                tile, pbr = H_SAP_PANEL, (0.75, 0.22, 0.15, 1.0)
            elif bname == "Santa_Hat_Cone":
                tile, pbr = H_HAT_RED, (0.02, 0.62, 0.04, 1.0)
            elif bname in ("Santa_Hat_Cuff", "Santa_Hat_Pom"):
                tile, pbr = H_SHERPA, (0.0, 0.85, 0.06, 1.0)

            for loop, (su, sv) in zip(f.loops, tri_uvs):
                wco = loop.vert.co
                if "Sclera" in bname:
                    loop[p_uv].uv = tile_uv_from_01(H_FUR_WHITE, 0.5, 0.5)
                    loop[p_pbr] = pbr
                elif "Iris" in bname:
                    u_eye = (wco.x - min_x) / span_x
                    v_eye = 1.0 - ((wco.z - min_z) / span_z)
                    loop[p_uv].uv = tile_uv_from_01(H_IRIS, u_eye, v_eye, pad=0.03)
                    loop[p_pbr] = (0.10, 0.06, 0.22, 1.0)
                elif "Pupil" in bname:
                    # Center of H_IRIS tile is jet-black pupil + upper-left studio catchlight!
                    u_p = 0.32 + ((wco.x - min_x) / span_x) * 0.36
                    v_p = 0.32 + (1.0 - ((wco.z - min_z) / span_z)) * 0.36
                    loop[p_uv].uv = tile_uv_from_01(H_IRIS, u_p, v_p, pad=0.03)
                    loop[p_pbr] = (0.08, 0.04, 0.05, 1.0)
                elif bname == "Kasimir_SAP_Plate":
                    # Direct upright "SAP" badge projection on front face!
                    u_sap = (wco.x - min_x) / span_x
                    v_sap = 1.0 - ((wco.z - min_z) / span_z)
                    loop[p_uv].uv = tile_uv_from_01(H_SAP_BADGE, u_sap, v_sap, pad=0.04)
                    loop[p_pbr] = (0.35, 0.18, 0.42, 1.0)
                else:
                    loop[p_uv].uv = tile_uv_from_01(tile, su, sv)
                    loop[p_pbr] = pbr

        tmp_m = bpy.data.meshes.new("TmpKasPart")
        part_bm.to_mesh(tmp_m)
        part_bm.free()
        hb.bm.from_mesh(tmp_m)
        bpy.data.meshes.remove(tmp_m)
        bpy.data.meshes.remove(temp_mesh)

    # Sculpted pilot flight-jacket shoulders + white tuxedo chest bib + paws on flight yoke!
    hb.add_sculpt_sphere(
        3, 0.142, scale=(1.28, 0.72, 0.72), center=(0.0, 0.055, 0.585),
        tile=H_SLEIGH_RED, pbr=(0.25, 0.35, 0.02, 0.95), uv_scale=2.2,
    )
    hb.add_sculpt_sphere(
        2, 0.088, scale=(0.95, 0.55, 0.85), center=(0.0, -0.025, 0.585),
        tile=H_FUR_WHITE, pbr=(0.02, 0.70, 0.02, 1.0), uv_scale=3.0,
    )
    for side in (-1.0, 1.0):
        # Fluffy white paws reaching forward toward cockpit controls!
        hb.add_sculpt_sphere(
            2, 0.048, scale=(1.0, 1.35, 0.85), center=(side * 0.11, -0.13, 0.54),
            tile=H_FUR_WHITE, pbr=(0.02, 0.68, 0.02, 1.0), uv_scale=3.5,
        )

    pivot = Vector((0.0, 0.0, 0.72))
    scale_f = 1.65
    for v in hb.bm.verts:
        v.co = (v.co - pivot) * scale_f

    orphan_data = {o.data for o in all_parts if o and o.data}
    for o in all_parts:
        if o:
            bpy.data.objects.remove(o, do_unlink=True)
    bpy.data.collections.remove(temp_col)
    for d in orphan_data:
        if isinstance(d, bpy.types.Mesh) and d.users == 0:
            bpy.data.meshes.remove(d)

    return hb.to_object("Kasimir_Pilot", col, preview_pos, TEX_DIR / "hero_holiday_atlas.webp")


def build_sleigh_fighter(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """High-poly sculpted Sleigh-Fighter Mk. IX (~7,800 tris): lofted aerodynamic fuselage,
    beveled X-foil wings, turbine intakes, ornate scrolled golden sleigh runners & multi-ring afterburners!
    """
    hb = HighPolyBuilder()
    hull_red = (0.38, 0.24, 0.0, 1.0)
    ivory_mat = (0.28, 0.28, 0.0, 1.0)
    gold_mat = (0.94, 0.18, 0.08, 1.0)
    sap_mat = (0.55, 0.22, 0.22, 1.0)
    gun_mat = (0.78, 0.30, 0.0, 0.92)
    glow_cyan = (0.10, 0.10, 0.98, 1.0)

    # 1. Smooth 11-station lofted aerodynamic starfighter fuselage (-Y nose -> +Y tail)
    fuselage_stations = [
        (Vector((0.0, -2.55, -0.06)), (0.04, 0.04), 0.0),
        (Vector((0.0, -2.25, -0.04)), (0.17, 0.13), 0.0),
        (Vector((0.0, -1.70, 0.00)), (0.34, 0.24), 0.0),
        (Vector((0.0, -1.05, 0.04)), (0.50, 0.34), 0.0),
        (Vector((0.0, -0.35, 0.06)), (0.58, 0.38), 0.0),
        (Vector((0.0, 0.35, 0.06)), (0.60, 0.40), 0.0),
        (Vector((0.0, 1.05, 0.05)), (0.55, 0.36), 0.0),
        (Vector((0.0, 1.65, 0.04)), (0.46, 0.31), 0.0),
        (Vector((0.0, 1.98, 0.03)), (0.36, 0.24), 0.0),
    ]
    hb.add_lofted_tube(fuselage_stations, 28, H_SLEIGH_RED, hull_red, v_repeats=2.0, flank_stripe_uv=True)

    # Golden sculpted nosecone spear & dorsal ivory spine
    hb.add_cyl(20, 0.18, 0.02, 0.72, center=(0.0, -2.42, -0.05), rot_deg=(90.0, 0.0, 0.0), tile=H_GOLD, pbr=gold_mat)
    hb.add_beveled_box((0.36, 2.85, 0.16), center=(0.0, 0.15, 0.36), tile=H_SLEIGH_IVORY, pbr=ivory_mat, taper_front=0.45, bevel=0.04)

    # Cockpit armored rim, SAP Blue forward cowling & glowing instrument console
    hb.add_beveled_box((0.86, 1.26, 0.26), center=(0.0, -0.18, 0.32), tile=H_COLLAR, pbr=gun_mat, taper_front=0.80, bevel=0.04)
    hb.add_beveled_box((0.82, 0.68, 0.14), center=(0.0, -1.02, 0.32), rot_deg=(18.0, 0.0, 0.0), tile=H_SAP_PANEL, pbr=sap_mat, taper_front=0.62, bevel=0.03)
    hb.add_beveled_box((0.46, 0.22, 0.14), center=(0.0, -0.68, 0.42), rot_deg=(-25.0, 0.0, 0.0), tile=H_CYAN_GLOW, pbr=glow_cyan, bevel=0.02)

    # Swept Beveled Wings with Custom Star-Paws Cat-Paw Squadron Rondel Livery!
    for side in (-1.0, 1.0):
        # Main wing mapped 1:1 onto H_SLEIGH_IVORY (Star-Paws Wing Livery + Cat-Paw Rondel + Flaps!)
        hb.add_beveled_box(
            (2.35, 1.48, 0.13),
            center=(side * 1.48, 0.28, -0.02),
            rot_deg=(0.0, side * -6.0, side * 14.0),
            tile=H_SLEIGH_IVORY,
            pbr=ivory_mat,
            taper_front=0.68,
            bevel=0.03,
        )
        hb.add_beveled_box(
            (2.28, 0.20, 0.15),
            center=(side * 1.48, -0.40, 0.01),
            rot_deg=(0.0, side * -6.0, side * 14.0),
            tile=H_GOLD,
            pbr=gold_mat,
            bevel=0.025,
        )

        # Cylindrical jet turbine wing-root intake + glowing fan core
        hb.add_cyl(18, 0.24, 0.20, 1.15, center=(side * 0.74, -0.05, 0.06), rot_deg=(90.0, 0.0, 0.0), tile=H_SLEIGH_IVORY, pbr=ivory_mat)
        hb.add_cyl(16, 0.17, 0.17, 0.12, center=(side * 0.74, -0.62, 0.06), rot_deg=(90.0, 0.0, 0.0), tile=H_CYAN_GLOW, pbr=glow_cyan)

        # Multi-stage Wingtip Peppermint Laser Pod & Cooling Rings
        wx, wz = side * 2.60, -0.15
        hb.add_cyl(16, 0.15, 0.13, 1.75, center=(wx, -0.12, wz), rot_deg=(90.0, 0.0, 0.0), tile=H_CANDY_SWIRL, pbr=(0.25, 0.20, 0.12, 1.0))
        hb.add_cyl(14, 0.075, 0.045, 1.05, center=(wx, -1.45, wz), rot_deg=(90.0, 0.0, 0.0), tile=H_GOLD, pbr=gold_mat)
        for ring_i in range(3):
            hb.add_cyl(14, 0.10, 0.10, 0.08, center=(wx, -1.12 - ring_i * 0.24, wz), rot_deg=(90.0, 0.0, 0.0), tile=H_GOLD, pbr=gold_mat)
        hb.add_sculpt_sphere(2, 0.09, center=(wx, -2.02, wz), tile=H_CYAN_GLOW, pbr=glow_cyan)

        # Smoothly Lofted Curved Golden Sleigh Runners with Ornamental Front Scroll!
        runner_pts: list[tuple[Vector, tuple[float, float], float]] = []
        # Rear kick-up -> flat glide rail -> graceful 210-degree front sleigh curl!
        for k in range(19):
            t = k / 18.0
            y = 1.55 - t * 2.85
            z = -0.54 + (0.14 if k == 0 else 0.0)
            runner_pts.append((Vector((side * 0.64, y, z)), (0.055, 0.065), 0.0))
        for k in range(1, 13):
            ang = -math.pi * 0.5 + (k / 12.0) * math.pi * 1.18
            cy, cz = -1.30, -0.22
            y = cy - math.cos(ang) * 0.34
            z = cz + math.sin(ang) * 0.32
            r_tap = max(0.025, 0.055 * (1.0 - k / 16.0))
            runner_pts.append((Vector((side * 0.64, y, z)), (r_tap, r_tap), 0.0))
        hb.add_lofted_tube(runner_pts, 14, H_GOLD, gold_mat, v_repeats=3.0)

        # Diagonal aerodynamic struts linking fuselage to golden sleigh runners
        for sy in (-0.72, 0.88):
            hb.add_cyl(12, 0.05, 0.05, 0.52, center=(side * 0.56, sy, -0.28), rot_deg=(0.0, side * 22.0, 0.0), tile=H_GOLD, pbr=gold_mat)

        # Twin Afterburner Thruster Bells + Glowing Hyper-Plasma Cores
        hb.add_cyl(20, 0.30, 0.23, 0.98, center=(side * 0.36, 1.85, 0.08), rot_deg=(90.0, 0.0, 0.0), tile=H_COLLAR, pbr=gun_mat)
        hb.add_cyl(18, 0.32, 0.28, 0.16, center=(side * 0.36, 2.28, 0.08), rot_deg=(90.0, 0.0, 0.0), tile=H_GOLD, pbr=gold_mat)
        hb.add_sculpt_sphere(2, 0.22, scale=(1.0, 0.65, 1.0), center=(side * 0.36, 2.30, 0.08), tile=H_CYAN_GLOW, pbr=glow_cyan)

    # Tail Vertical Stabilizer Fin + Golden Star Crest
    hb.add_beveled_box((0.11, 1.05, 0.82), center=(0.0, 1.42, 0.62), rot_deg=(-22.0, 0.0, 0.0), tile=H_SAP_PANEL, pbr=sap_mat, taper_front=0.48, bevel=0.025)
    hb.add_beveled_box((0.13, 0.22, 0.78), center=(0.0, 1.12, 0.62), rot_deg=(-22.0, 0.0, 0.0), tile=H_GOLD, pbr=gold_mat, bevel=0.02)

    # Glowing Holiday Fairy-Lights along fuselage chines!
    bulb_tiles = [H_HAT_RED, H_GIFT_WRAP, H_GOLD_RIBBON, H_CYAN_GLOW]
    for i in range(7):
        bt = bulb_tiles[i % len(bulb_tiles)]
        y = -1.25 + i * 0.45
        for side in (-1.0, 1.0):
            hb.add_sculpt_sphere(1, 0.062, center=(side * 0.54, y, 0.22), tile=bt, pbr=(0.1, 0.15, 0.95, 1.0))

    return hb.to_object("Sleigh_Fighter", col, preview_pos, TEX_DIR / "hero_holiday_atlas.webp")


def _add_curved_horn(
    hb: HighPolyBuilder,
    base: Vector,
    side: float,
    length: float,
    base_r: float,
    sweep_up: float = 1.0,
) -> None:
    pts: list[tuple[Vector, tuple[float, float], float]] = []
    steps = 15
    for i in range(steps):
        t = i / (steps - 1)
        x = base.x + side * (math.sin(t * 1.45) * length * 0.58)
        y = base.y - math.sin(t * 1.85) * length * 0.48
        z = base.z + (t ** 0.82) * length * 0.75 * sweep_up
        r = max(0.018, base_r * ((1.0 - t) ** 0.88))
        pts.append((Vector((x, y, z)), (r, r * 0.92), 0.0))
    hb.add_lofted_tube(pts, 14, K_HORN, (0.08, 0.52, 0.0, 1.0), v_repeats=2.0)


def build_krampus_raider(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """High-detail horned biomechanical Krampus Interceptor (~5,200 tris)."""
    hb = HighPolyBuilder()
    obs = (0.68, 0.32, 0.0, 1.0)
    crim = (0.48, 0.28, 0.04, 1.0)
    eye_glow = (0.10, 0.12, 0.98, 1.0)
    plasma_glow = (0.10, 0.12, 0.96, 1.0)

    # Sculpted armored skull fuselage + brow & jaw plates
    hb.add_sculpt_sphere(3, 0.76, scale=(1.08, 1.28, 0.95), center=(0.0, 0.0, 0.0), tile=K_OBSIDIAN, pbr=obs, jitter=0.04, seed=12)
    hb.add_beveled_box((1.18, 0.85, 0.28), center=(0.0, -0.35, 0.48), rot_deg=(18.0, 0.0, 0.0), tile=K_CRIMSON, pbr=crim, taper_front=0.65, bevel=0.035)

    for side in (-1.0, 1.0):
        # Glowing molten Krampus eyes
        hb.add_beveled_box((0.30, 0.18, 0.15), center=(side * 0.28, -0.84, 0.14), rot_deg=(0.0, side * 20.0, -side * 12.0), tile=K_FIRE_GLOW, pbr=eye_glow, bevel=0.02)
        # Ridged curved demon horns!
        _add_curved_horn(hb, Vector((side * 0.36, -0.10, 0.56)), side, 1.55, 0.19)

        # Heavy wing-pylon struts + curved 3-panel gothic scythe wings with shark-teeth warpaint!
        hb.add_cyl(14, 0.13, 0.13, 1.15, center=(side * 0.96, 0.0, 0.0), rot_deg=(0.0, 90.0, 0.0), tile=K_GUNMETAL, pbr=obs)
        for seg_z, pitch_a in ((0.68, -24.0), (0.0, 0.0), (-0.68, 24.0)):
            wing_tile = K_CRIMSON if seg_z == 0.0 else K_OBSIDIAN
            hb.add_beveled_box(
                (0.13, 2.35, 0.82),
                center=(side * (1.52 - abs(seg_z) * 0.18), -0.08, seg_z),
                rot_deg=(0.0, side * (pitch_a * -0.8), 0.0),
                tile=wing_tile,
                pbr=obs,
                taper_front=0.58,
                bevel=0.028,
            )
            hb.add_beveled_box(
                (0.16, 2.15, 0.14),
                center=(side * (1.53 - abs(seg_z) * 0.18), -0.08, seg_z + (0.36 if seg_z >= 0 else -0.36)),
                rot_deg=(0.0, side * (pitch_a * -0.8), 0.0),
                tile=K_CRIMSON,
                pbr=crim,
                bevel=0.02,
            )
        # Wingtip fel-green plasma cannons
        hb.add_cyl(12, 0.08, 0.05, 0.95, center=(side * 1.48, -1.25, 0.0), rot_deg=(90.0, 0.0, 0.0), tile=K_GUNMETAL, pbr=obs)
        hb.add_sculpt_sphere(2, 0.11, center=(side * 1.48, -1.75, 0.0), tile=K_GREEN_GLOW, pbr=plasma_glow)

    hb.add_cyl(16, 0.34, 0.26, 0.45, center=(0.0, 0.88, 0.0), rot_deg=(90.0, 0.0, 0.0), tile=K_GUNMETAL, pbr=obs)
    hb.add_sculpt_sphere(2, 0.25, scale=(1.0, 0.5, 1.0), center=(0.0, 1.08, 0.0), tile=K_FIRE_GLOW, pbr=eye_glow)
    return hb.to_object("Krampus_Raider", col, preview_pos, TEX_DIR / "cosmic_krampus_atlas.webp")


def build_krampus_grappler(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """Heavy industrial Krampus Gift-Thief barge with articulated talons & glowing tractor dish (~4,800 tris)."""
    hb = HighPolyBuilder()
    vio = (0.55, 0.34, 0.04, 1.0)
    gun = (0.78, 0.28, 0.0, 0.95)
    beam = (0.10, 0.12, 0.98, 1.0)

    hb.add_beveled_box((1.95, 2.65, 0.98), center=(0.0, 0.0, 0.18), tile=K_VIOLET, pbr=vio, taper_front=0.74, bevel=0.06)
    hb.add_beveled_box((1.45, 1.65, 0.48), center=(0.0, 0.22, 0.78), tile=K_OBSIDIAN, pbr=gun, taper_front=0.78, bevel=0.045)

    # Ventral concentric glowing green Tractor-Beam Emitter Dish
    hb.add_cyl(20, 0.68, 0.48, 0.28, center=(0.0, -0.12, -0.38), tile=K_GUNMETAL, pbr=gun)
    hb.add_cyl(20, 0.52, 0.32, 0.18, center=(0.0, -0.12, -0.48), tile=K_GREEN_GLOW, pbr=beam)

    for side in (-1.0, 1.0):
        _add_curved_horn(hb, Vector((side * 0.68, -0.32, 0.86)), side, 1.45, 0.21)
        # Articulated 2-segment mechanical gift-snatching claws!
        for z_off in (-0.15, -0.52):
            hb.add_beveled_box((0.18, 0.92, 0.18), center=(side * 0.92, -1.15, z_off), rot_deg=(0.0, 0.0, side * -22.0), tile=K_GUNMETAL, pbr=gun, bevel=0.025)
            hb.add_beveled_box((0.14, 0.78, 0.16), center=(side * 0.66, -1.78, z_off - 0.10), rot_deg=(-12.0, 0.0, side * 26.0), tile=K_HORN, pbr=(0.72, 0.28, 0.0, 1.0), taper_front=0.25, bevel=0.02)
        # Rear engine pods
        hb.add_cyl(16, 0.34, 0.26, 0.75, center=(side * 0.62, 1.42, 0.18), rot_deg=(90.0, 0.0, 0.0), tile=K_GUNMETAL, pbr=gun)
        hb.add_sculpt_sphere(2, 0.25, center=(side * 0.62, 1.76, 0.18), tile=K_FIRE_GLOW, pbr=beam)

    return hb.to_object("Krampus_Grappler", col, preview_pos, TEX_DIR / "cosmic_krampus_atlas.webp")


def build_krampus_boss(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """Colossal Mecha-Krampus Dreadnought capital ship (~7,200 tris) with greebled hull,
    turret batteries, bridge skull citadel, giant curved horns & molten Furnace Core!
    """
    hb = HighPolyBuilder()
    dread = (0.65, 0.34, 0.0, 1.0)
    crim = (0.52, 0.26, 0.06, 1.0)
    fire = (0.10, 0.10, 0.98, 1.0)

    # Tiered Star-Destroyer armored hull wedge
    hb.add_beveled_box((5.8, 8.2, 1.35), center=(0.0, 0.0, 0.0), tile=K_DREAD_HULL, pbr=dread, taper_front=0.32, bevel=0.08, uv_scale=0.28)
    hb.add_beveled_box((3.6, 7.0, 0.68), center=(0.0, 0.35, 0.88), tile=K_CRIMSON, pbr=crim, taper_front=0.40, bevel=0.06, uv_scale=0.32)
    hb.add_beveled_box((2.1, 4.8, 0.55), center=(0.0, 0.95, 1.38), tile=K_OBSIDIAN, pbr=dread, taper_front=0.52, bevel=0.05)

    # Command Citadel Skull & Colossal Ridged Dreadnought Horns
    hb.add_beveled_box((2.35, 2.25, 1.75), center=(0.0, 1.65, 2.25), tile=K_OBSIDIAN, pbr=dread, taper_front=0.76, bevel=0.06)
    for side in (-1.0, 1.0):
        hb.add_beveled_box((0.52, 0.24, 0.28), center=(side * 0.56, 0.52, 2.42), rot_deg=(0.0, side * 14.0, 0.0), tile=K_FIRE_GLOW, pbr=fire, bevel=0.02)
        _add_curved_horn(hb, Vector((side * 0.95, 1.45, 2.85)), side, 3.6, 0.44)

        # Broadside armored sponsons + 3 turbo-laser turret batteries per side
        hb.add_beveled_box((1.45, 4.4, 0.78), center=(side * 3.15, 0.75, -0.05), tile=K_CRIMSON, pbr=crim, taper_front=0.55, bevel=0.05)
        for ty in (-0.9, 0.6, 2.1):
            hb.add_cyl(12, 0.28, 0.22, 0.32, center=(side * 3.15, ty, 0.45), tile=K_GUNMETAL, pbr=dread)
            hb.add_cyl(10, 0.08, 0.06, 0.65, center=(side * 3.15, ty - 0.35, 0.52), rot_deg=(90.0, 0.0, 0.0), tile=K_GUNMETAL, pbr=dread)

        # Rear capital thruster banks
        hb.add_cyl(18, 0.62, 0.48, 0.85, center=(side * 1.65, 4.25, 0.12), rot_deg=(90.0, 0.0, 0.0), tile=K_GUNMETAL, pbr=dread)
        hb.add_sculpt_sphere(2, 0.46, center=(side * 1.65, 4.58, 0.12), tile=K_FIRE_GLOW, pbr=fire)

    # Central Molten Furnace Maw Core + armored jaw teeth!
    hb.add_cyl(20, 1.15, 0.95, 0.65, center=(0.0, -1.85, 0.18), rot_deg=(90.0, 0.0, 0.0), tile=K_GUNMETAL, pbr=dread)
    hb.add_sculpt_sphere(3, 0.92, center=(0.0, -1.95, 0.18), tile=K_FIRE_GLOW, pbr=fire)
    return hb.to_object("Krampus_Boss", col, preview_pos, TEX_DIR / "cosmic_krampus_atlas.webp")


def build_gift_box(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """Luxury beveled Holiday Gift Box wrapped in snowflake foil with sculpted 8-loop satin bow (~2,800 tris)."""
    hb = HighPolyBuilder()
    foil = (0.35, 0.26, 0.04, 1.0)
    gold_rib = (0.85, 0.22, 0.15, 1.0)

    hb.add_beveled_box((1.18, 1.18, 1.18), center=(0.0, 0.0, 0.0), tile=H_GIFT_WRAP, pbr=foil, bevel=0.065, uv_scale=0.82)
    # Raised satin gold cross-ribbons
    hb.add_beveled_box((1.24, 0.26, 1.24), center=(0.0, 0.0, 0.0), tile=H_GOLD_RIBBON, pbr=gold_rib, bevel=0.025, uv_scale=0.9)
    hb.add_beveled_box((0.26, 1.24, 1.24), center=(0.0, 0.0, 0.0), tile=H_GOLD_RIBBON, pbr=gold_rib, bevel=0.025, uv_scale=0.9)

    # Sculpted curved 6-loop silk rosette bow on top!
    for i in range(6):
        ang = math.radians(i * 60.0)
        loop_pts: list[tuple[Vector, tuple[float, float], float]] = []
        for s in range(11):
            t = (s / 10.0) * math.pi
            r_out = math.sin(t) * 0.44
            z_up = 0.62 + math.sin(t * 0.85) * 0.26 * (1.0 - s / 14.0)
            p = Vector((math.cos(ang) * r_out, math.sin(ang) * r_out, z_up))
            loop_pts.append((p, (0.085, 0.032), 0.0))
        hb.add_lofted_tube(loop_pts, 10, H_HAT_RED, (0.30, 0.24, 0.14, 1.0), cap_ends=True)

    hb.add_sculpt_sphere(2, 0.13, center=(0.0, 0.0, 0.68), tile=H_GOLD, pbr=gold_rib)
    return hb.to_object("Gift_Box", col, preview_pos, TEX_DIR / "hero_holiday_atlas.webp")


def build_candy_cane(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """High-poly smooth spiral-wrapped Peppermint Candy Cane inside a beveled 3D Golden Star Halo (~3,900 tris)."""
    hb = HighPolyBuilder()
    glaze = (0.18, 0.14, 0.22, 1.0)
    halo_gold = (0.95, 0.16, 0.55, 1.0)

    # Continuous 34-station smooth path from bottom stem through 195-degree top hook!
    cane_pts: list[tuple[Vector, tuple[float, float], float]] = []
    for i in range(16):
        z = -0.82 + (i / 15.0) * 1.38
        cane_pts.append((Vector((-0.24, 0.0, z)), (0.145, 0.145), 0.0))
    hook_cx, hook_cz, hook_R = 0.12, 0.56, 0.36
    for i in range(1, 19):
        ang = math.pi - (i / 18.0) * (math.pi * 1.08)
        x = hook_cx + math.cos(ang) * hook_R
        z = hook_cz + math.sin(ang) * hook_R
        cane_pts.append((Vector((x, 0.0, z)), (0.145, 0.145), 0.0))

    hb.add_lofted_tube(cane_pts, 24, H_CANDY_SWIRL, glaze, v_repeats=3.0)

    # Smooth 28-segment circular golden halo + 8 holiday star points!
    halo_pts: list[tuple[Vector, tuple[float, float], float]] = []
    ring_R = 1.18
    for i in range(29):
        a = (i / 28.0) * math.tau
        halo_pts.append((Vector((math.cos(a) * ring_R, 0.0, math.sin(a) * ring_R)), (0.055, 0.055), 0.0))
    hb.add_lofted_tube(halo_pts, 12, H_GOLD, halo_gold, cap_ends=False, v_repeats=4.0)

    for i in range(8):
        a = (i / 8.0) * math.tau
        deg = math.degrees(a)
        hb.add_cyl(
            6, 0.09, 0.015, 0.28,
            center=(math.cos(a) * (ring_R + 0.12), 0.0, math.sin(a) * (ring_R + 0.12)),
            rot_deg=(0.0, 90.0 - deg, 0.0),
            tile=H_GOLD,
            pbr=halo_gold,
        )

    return hb.to_object("Candy_Cane", col, preview_pos, TEX_DIR / "hero_holiday_atlas.webp")


def build_asteroid(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """High-detail cratered chondrite Asteroid (~5,400 tris) with jutting translucent glacial crystals."""
    hb = HighPolyBuilder()
    hb.add_sculpt_sphere(
        5, 1.02, scale=(1.18, 0.94, 0.88),
        tile=K_ROCK, pbr=(0.06, 0.84, 0.0, 1.0),
        crater_sculpt=True, jitter=0.18, seed=42, uv_scale=0.62,
    )
    # Protruding faceted space-ice crystal spires
    crystals = [
        ((0.46, -0.28, 0.56), (-28.0, 32.0, 12.0), 0.62, 0.24),
        ((0.62, -0.05, 0.34), (-14.0, 58.0, -20.0), 0.48, 0.18),
        ((-0.42, 0.36, -0.45), (135.0, -28.0, 0.0), 0.52, 0.20),
    ]
    for cpos, rot_d, h, r in crystals:
        hb.add_cyl(6, r, 0.03, h, center=cpos, rot_deg=rot_d, tile=K_ICE, pbr=(0.25, 0.14, 0.24, 1.0), uv_scale=0.9)
    return hb.to_object("Asteroid", col, preview_pos, TEX_DIR / "cosmic_krampus_atlas.webp")


def build_coal_mine(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """Craggy volcanic Coal-Mine (~3,400 tris) split by glowing magma fissures & machined hazard spikes."""
    hb = HighPolyBuilder()
    hb.add_sculpt_sphere(
        3, 0.74,
        tile=K_COAL_LAVA, pbr=(0.12, 0.72, 0.42, 1.0),
        crater_sculpt=False, jitter=0.11, seed=19, uv_scale=0.72,
    )
    dirs = [
        (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1),
        (1, 1, 1), (-1, 1, 1), (1, -1, 1), (-1, -1, 1),
        (1, 1, -1), (-1, 1, -1), (1, -1, -1), (-1, -1, -1),
    ]
    for dx, dy, dz in dirs:
        v = Vector((dx, dy, dz)).normalized()
        rot_deg = tuple(math.degrees(a) for a in Vector((0.0, 0.0, 1.0)).rotation_difference(v).to_euler("XYZ"))
        is_cardinal = (abs(dx) + abs(dy) + abs(dz) == 1)
        hb.add_cyl(12, 0.19, 0.17, 0.12, center=tuple(v * 0.68), rot_deg=rot_deg, tile=K_GUNMETAL, pbr=(0.82, 0.28, 0.0, 0.9))
        hb.add_cyl(
            10, 0.14, 0.02, 0.56,
            center=tuple(v * 0.92), rot_deg=rot_deg,
            tile=K_FIRE_GLOW if is_cardinal else K_OBSIDIAN,
            pbr=(0.15, 0.20, 0.96, 1.0) if is_cardinal else (0.72, 0.34, 0.0, 1.0),
        )
    return hb.to_object("Coal_Mine", col, preview_pos, TEX_DIR / "cosmic_krampus_atlas.webp")


def build_comet_core(col: bpy.types.Collection, preview_pos: tuple[float, float, float]) -> bpy.types.Object:
    """Radiant crystalline Halley's Frost-Comet nucleus (~3,100 tris) with 10 faceted quartz spires."""
    hb = HighPolyBuilder()
    hb.add_sculpt_sphere(
        4, 0.86, scale=(0.92, 1.32, 0.92),
        tile=K_ICE, pbr=(0.22, 0.12, 0.68, 1.0),
        jitter=0.15, seed=99, uv_scale=0.75,
    )
    rng = random.Random(77)
    for i in range(10):
        ang = (i / 10.0) * math.tau
        tilt = rng.uniform(-75.0, -35.0)
        hb.add_cyl(
            7, 0.24, 0.025, rng.uniform(1.05, 1.55),
            center=(math.cos(ang) * 0.45, 0.35, math.sin(ang) * 0.45),
            rot_deg=(tilt, 0.0, math.degrees(ang)),
            tile=K_COMET_GLOW if i % 2 == 0 else K_ICE,
            pbr=(0.18, 0.08, 0.88, 1.0),
        )
    return hb.to_object("Comet_Core", col, preview_pos, TEX_DIR / "cosmic_krampus_atlas.webp")


def main() -> None:
    col = reset_workbench_collection()

    specs = [
        ("kasimir_pilot", build_kasimir_pilot(col, (-6.0, 0.0, 0.0)), 68.0),
        ("sleigh_hull", build_sleigh_fighter(col, (-1.8, 0.0, 0.0)), 46.0),
        ("krampus_raider", build_krampus_raider(col, (2.6, 0.0, 0.0)), 46.0),
        ("krampus_grappler", build_krampus_grappler(col, (6.6, 0.0, 0.0)), 44.0),
        ("krampus_boss", build_krampus_boss(col, (0.0, 9.0, 0.0)), 42.0),
        ("gift_box", build_gift_box(col, (-6.0, -4.2, 0.0)), 48.0),
        ("candy_cane", build_candy_cane(col, (-3.0, -4.2, 0.0)), 65.0),
        ("asteroid", build_asteroid(col, (0.0, -4.2, 0.0)), 52.0),
        ("coal_mine", build_coal_mine(col, (3.0, -4.2, 0.0)), 48.0),
        ("comet_core", build_comet_core(col, (6.0, -4.2, 0.0)), 32.0),
    ]

    total_bytes = 0
    total_tris = 0
    for slug, obj, crease in specs:
        out_file = OUT_DIR / f"{slug}.spmesh"
        vc, tc, sz = write_spmesh_v2(obj.data, out_file, crease_deg=crease)
        total_bytes += sz
        total_tris += tc
        print(f"Exported {out_file.name:24s} | {vc:6d} verts | {tc:6d} tris | {sz / 1024:7.1f} KB")

    print(f"Total High-Poly SPMS v2 library: {total_tris} tris ({total_bytes / 1024:7.1f} KB raw)")


if __name__ == "__main__":
    main()
