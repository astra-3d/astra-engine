"""Makes figure.glb: a simple person with bones, fingers and seven movements.

    python3 figure.py figure.glb

Feet follow paths over the ground and the legs are worked out from them, so nothing slides.
Needs nothing but Python. The figure looks along -Z, like everything in Astra Engine.
"""

import json
import math
import struct
import sys

TAU = math.tau


def add(a, b): return [x + y for x, y in zip(a, b)]
def sub(a, b): return [x - y for x, y in zip(a, b)]
def mul(a, s): return [x * s for x in a]
def dot(a, b): return sum(x * y for x, y in zip(a, b))
def cross(a, b): return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
def norm(a):
    n = math.sqrt(dot(a, a)) or 1.0
    return [x / n for x in a]


def qmul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return [aw*bx+ax*bw+ay*bz-az*by, aw*by-ax*bz+ay*bw+az*bx,
            aw*bz+ax*by-ay*bx+az*bw, aw*bw-ax*bx-ay*by-az*bz]


def axis(v, degrees):
    s = math.sin(math.radians(degrees) / 2)
    return [v[0]*s, v[1]*s, v[2]*s, math.cos(math.radians(degrees) / 2)]


def euler(x=0.0, y=0.0, z=0.0):
    """Degrees, first around z, then x, then y."""
    return qmul(axis([0, 1, 0], y), qmul(axis([1, 0, 0], x), axis([0, 0, 1], z)))


# Joints: name, the one above, and where they are in the standing figure. It looks along -Z, so
# its left is -X.
JOINTS = []
PLACE = {}
PARENT = {}


def joint(name, parent, place):
    JOINTS.append(name)
    PLACE[name] = place
    PARENT[name] = parent


HIP_Y = 0.93
THIGH = 0.43
SHIN = 0.42
joint('Root', None, [0, 0, 0])
joint('Hips', 'Root', [0, 0.97, 0])
joint('Spine', 'Hips', [0, 1.09, 0])
joint('Chest', 'Spine', [0, 1.25, 0])
joint('Neck', 'Chest', [0, 1.48, 0.01])
joint('Head', 'Neck', [0, 1.57, 0])
for s, x in (('L', -1), ('R', 1)):
    joint('Thigh' + s, 'Hips', [0.095*x, HIP_Y, 0])
    joint('Shin' + s, 'Thigh' + s, [0.095*x, HIP_Y - THIGH, 0])
    joint('Foot' + s, 'Shin' + s, [0.095*x, HIP_Y - THIGH - SHIN, 0])
    joint('Toe' + s, 'Foot' + s, [0.095*x, 0.025, -0.13])
    joint('Shoulder' + s, 'Chest', [0.05*x, 1.42, 0])
    joint('Arm' + s, 'Shoulder' + s, [0.19*x, 1.41, 0])
    joint('Elbow' + s, 'Arm' + s, [0.19*x, 1.13, 0])
    joint('Hand' + s, 'Elbow' + s, [0.19*x, 0.88, 0])
    for f, z in enumerate((-0.036, -0.012, 0.012, 0.034)):
        up = 'Hand' + s
        long = [0.036, 0.04, 0.037, 0.03][f]
        y = 0.795
        for k in range(3):
            name = f'Finger{f}{k}{s}'
            joint(name, up, [0.19*x, y, z])
            up, y = name, y - long * [1, .7, .6][k]
    up = 'Hand' + s
    for k in range(3):
        name = f'Thumb{k}{s}'
        joint(name, up, [(0.19 - 0.012 - 0.008*k)*x, 0.85 - 0.028*k, -0.045 - 0.014*k])
        up = name

# Shapes: rings along a line, each with weights.
MATERIALS = {
    'skin': ([0.78, 0.52, 0.38], .75), 'shirt': ([0.10, 0.33, 0.40], .9),
    'trousers': ([0.075, 0.085, 0.12], .95), 'shoes': ([0.10, 0.055, 0.03], .6),
    'hair': ([0.06, 0.03, 0.018], .8), 'eyes': ([0.012, 0.012, 0.016], .25),
    'belt': ([0.16, 0.08, 0.035], .55),
}
PARTS = {m: {'p': [], 'n': [], 'j': [], 'w': [], 'i': []} for m in MATERIALS}


def tube(material, rings, sides, power=2.0):
    """rings: (middle, half width x, half width z, weights, tilt of the ring) from one end to the other."""
    part = PARTS[material]
    first = len(part['p'])
    points = []
    for middle, rx, rz, weights, *axes in rings:
        ax, az = axes if axes else ([1, 0, 0], [0, 0, 1])
        row = []
        for k in range(sides):
            a = TAU * k / sides
            c, s = math.cos(a), math.sin(a)
            # A power above 2 makes it a little square, like a chest.
            c = math.copysign(abs(c) ** (2 / power), c)
            s = math.copysign(abs(s) ** (2 / power), s)
            row.append(add(middle, add(mul(ax, rx * c), mul(az, rz * s))))
        points.append((row, weights))
    faces = []
    n = len(points)
    for r in range(n - 1):
        for k in range(sides):
            a, b = r * sides + k, r * sides + (k + 1) % sides
            faces += [[a, a + sides, b], [b, a + sides, b + sides]]
    flat = [(p, w) for row, w in points for p in row]
    # Closed at both ends with a point.
    for row, r in ((0, 0), (n - 1, 1)):
        middle = mul([sum(p[i] for p in points[row][0]) for i in range(3)], 1 / sides)
        flat.append((middle, points[row][1]))
        for k in range(sides):
            a, b = row * sides + k, row * sides + (k + 1) % sides
            faces.append([len(flat) - 1, a, b] if r == 0 else [len(flat) - 1, b, a])
    # The way that faces look depends on how the rings go; make them look outwards.
    center = mul([sum(p[0][i] for p in flat) for i in range(3)], 1 / len(flat))
    out = 0.0
    for a, b, c in faces:
        pa, pb, pc = flat[a][0], flat[b][0], flat[c][0]
        out += dot(cross(sub(pb, pa), sub(pc, pa)), sub(mul(add(add(pa, pb), pc), 1/3), center))
    if out < 0:
        faces = [[a, c, b] for a, b, c in faces]
    normals = [[0, 0, 0] for _ in flat]
    for a, b, c in faces:
        pa, pb, pc = flat[a][0], flat[b][0], flat[c][0]
        nn = cross(sub(pb, pa), sub(pc, pa))
        for v in (a, b, c):
            normals[v] = add(normals[v], nn)
    for (p, w), nn in zip(flat, normals):
        pairs = sorted(w.items(), key=lambda x: -x[1])[:4]
        pairs += [('Root', 0.0)] * (4 - len(pairs))
        total = sum(x[1] for x in pairs)
        part['p'].append(p)
        part['n'].append(norm(nn))
        part['j'].append([JOINTS.index(x[0]) for x in pairs])
        part['w'].append([x[1] / total for x in pairs])
    part['i'] += [first + v for f in faces for v in f]


def build():
    # Trunk.
    tube('shirt', [
        ([0, .985, 0], .150, .098, {'Hips': 1}),
        ([0, 1.04, 0], .146, .096, {'Hips': .7, 'Spine': .3}),
        ([0, 1.12, 0], .138, .092, {'Spine': .8, 'Hips': .2}),
        ([0, 1.20, 0], .148, .098, {'Spine': .5, 'Chest': .5}),
        ([0, 1.29, 0], .166, .106, {'Chest': 1}),
        ([0, 1.37, .002], .172, .104, {'Chest': 1}),
        ([0, 1.435, .006], .150, .084, {'Chest': 1}),
        ([0, 1.475, .010], .088, .064, {'Chest': .8, 'Neck': .2}),
        ([0, 1.495, .010], .062, .056, {'Neck': .7, 'Chest': .3}),
    ], 14, 2.5)
    tube('belt', [([0, .965, 0], .148, .099, {'Hips': 1}), ([0, .968, 0], .155, .104, {'Hips': 1}),
                  ([0, 1.0, 0], .155, .104, {'Hips': 1}), ([0, 1.003, 0], .148, .099, {'Hips': 1})], 14, 2.5)
    tube('trousers', [
        ([0, .84, 0], .070, .070, {'Hips': 1}), ([0, .875, 0], .135, .096, {'Hips': 1}),
        ([0, .92, 0], .154, .103, {'Hips': 1}), ([0, .975, 0], .150, .099, {'Hips': 1}),
    ], 14, 2.4)
    # Head.
    tube('skin', [([0, 1.45, .010], .052, .050, {'Chest': .5, 'Neck': .5}),
                  ([0, 1.51, .008], .047, .049, {'Neck': 1}),
                  ([0, 1.57, .002], .049, .053, {'Neck': .4, 'Head': .6})], 10)
    head = [(1.555, .030, .040, -.030), (1.575, .054, .066, -.018), (1.61, .069, .082, -.008),
            (1.655, .076, .092, 0), (1.70, .077, .095, .003), (1.74, .068, .086, .004),
            (1.77, .046, .060, .004), (1.785, .018, .024, .004)]
    tube('skin', [([0, y, z], x, d, {'Head': 1}) for y, x, d, z in head], 14, 2.2)
    tube('skin', [([0, 1.672, -.088], .008, .010, {'Head': 1}), ([0, 1.65, -.098], .012, .014, {'Head': 1}),
                  ([0, 1.632, -.099], .015, .015, {'Head': 1}), ([0, 1.624, -.092], .009, .010, {'Head': 1})], 6)
    hair = [(1.625, .070, .050, .046), (1.66, .080, .066, .034), (1.70, .083, .084, .020),
            (1.735, .078, .094, .006), (1.768, .060, .078, .002), (1.795, .034, .046, .002), (1.803, .012, .016, .002)]
    tube('hair', [([0, y, z], x, d, {'Head': 1}) for y, x, d, z in hair], 14, 2.2)
    for x in (-1, 1):
        tube('eyes', [([.030*x, 1.679, -.083], .006, .008, {'Head': 1}), ([.030*x, 1.672, -.084], .011, .010, {'Head': 1}),
                      ([.030*x, 1.664, -.083], .006, .008, {'Head': 1})], 6)
        tube('skin', [([.077*x, 1.69, .006], .006, .014, {'Head': 1}), ([.082*x, 1.665, .008], .007, .017, {'Head': 1}),
                      ([.077*x, 1.638, .004], .005, .009, {'Head': 1})], 6)
    for s, x in (('L', -1), ('R', 1)):
        T, S, F, O = 'Thigh' + s, 'Shin' + s, 'Foot' + s, 'Toe' + s
        c = .095 * x
        knee, ankle = HIP_Y - THIGH, HIP_Y - THIGH - SHIN
        tube('trousers', [
            ([c*.86, .925, 0], .070, .088, {'Hips': .8, T: .2}),
            ([c*.95, .86, 0], .083, .092, {'Hips': .35, T: .65}),
            ([c, .76, 0], .079, .086, {T: 1}), ([c, .63, 0], .067, .073, {T: 1}),
            ([c, knee+.06, 0], .057, .062, {T: .85, S: .15}), ([c, knee, -.003], .054, .060, {T: .5, S: .5}),
            ([c, knee-.06, .003], .052, .058, {T: .15, S: .85}), ([c, .35, .010], .053, .060, {S: 1}),
            ([c, .22, .006], .046, .051, {S: 1}), ([c, .105, 0], .044, .050, {S: 1}),
        ], 10)
        X, Z = [1, 0, 0], [0, 1, 0]
        tube('shoes', [([c, .15, .002], .036, .041, {S: 1}), ([c, ankle+.02, .004], .038, .046, {S: .4, F: .6}),
                       ([c, .05, .006], .040, .056, {F: 1}), ([c, .004, .008], .037, .054, {F: 1})], 10)
        tube('shoes', [([c, .036, .064], .024, .028, {F: 1}, X, Z), ([c, .041, .045], .038, .040, {F: 1}, X, Z),
                       ([c, .046, -.02], .041, .045, {F: 1}, X, Z), ([c*1.02, .038, -.085], .045, .037, {F: .8, O: .2}, X, Z),
                       ([c*1.03, .031, -.135], .046, .030, {F: .35, O: .65}, X, Z), ([c*1.02, .026, -.18], .037, .025, {O: 1}, X, Z),
                       ([c, .022, -.205], .018, .015, {O: 1}, X, Z)], 10, 2.6)
        C, A, E, H = 'Shoulder' + s, 'Arm' + s, 'Elbow' + s, 'Hand' + s
        a = .19 * x
        slope = norm([x*.9, -.45, 0])
        side = [slope[1]*x, -slope[0]*x, 0]
        tube('shirt', [
            ([.10*x, 1.425, .004], .050, .062, {'Chest': .8, C: .2}, mul(side, -1), [0, 0, 1]),
            ([.150*x, 1.425, .002], .056, .064, {C: .7, 'Chest': .3}, mul(side, -1), [0, 0, 1]),
            ([.185*x, 1.395, 0], .055, .061, {A: .6, C: .4}, mul(norm(add(side, [-1.2*x*x, 0, 0])), -1), [0, 0, 1]),
            ([a*1.01, 1.33, 0], .049, .054, {A: 1}), ([a, 1.24, 0], .044, .049, {A: 1}),
            ([a, 1.18, 0], .040, .044, {A: .85, E: .15}), ([a, 1.13, .002], .039, .043, {A: .5, E: .5}),
            ([a, 1.08, 0], .040, .043, {A: .15, E: .85}), ([a, 1.045, 0], .042, .045, {E: 1}),
            ([a, 1.04, 0], .037, .040, {E: 1}),
        ], 10)
        tube('skin', [([a, 1.06, 0], .032, .036, {E: 1}), ([a, 1.0, 0], .033, .037, {E: 1}), ([a, .93, 0], .026, .030, {E: 1}),
                      ([a, .885, 0], .021, .027, {E: .5, H: .5}), ([a, .85, -.001], .019, .036, {H: 1}),
                      ([a, .805, -.001], .017, .043, {H: 1}), ([a, .787, -.001], .012, .040, {H: 1})], 8)
        for f in range(4):
            names = [f'Finger{f}{k}{s}' for k in range(3)]
            at = [PLACE[n] for n in names]
            tip = add(at[2], [0, -.022, 0])
            tube('skin', [(add(at[0], [0, .012, 0]), .010, .010, {H: 1}), (at[1], .0092, .0092, {names[0]: .5, names[1]: .5}),
                          (at[2], .0082, .0082, {names[1]: .5, names[2]: .5}), (tip, .0055, .0055, {names[2]: 1})], 5)
        names = [f'Thumb{k}{s}' for k in range(3)]
        at = [PLACE[n] for n in names]
        tube('skin', [(add(at[0], [.002*x, .012, .012]), .012, .013, {H: 1}), (at[1], .0105, .0115, {names[0]: .5, names[1]: .5}),
                      (at[2], .0095, .0105, {names[1]: .5, names[2]: .5}), (add(at[2], [-.004*x, -.022, -.008]), .006, .007, {names[2]: 1})], 6)


# Movements. A pose is the turns of joints in degrees, the way of the hips, and the feet: where
# each ankle is, and how much its foot points down.
def leg(s, x, hips, hip_turn, ankle, pitch, toe, out):
    """The turns of a leg that puts its ankle at a place, with the knee to the front."""
    offset = [.095*x, HIP_Y - .97, 0]
    top = add(hips, rotate(hip_turn, offset))
    way = rotate(conj(hip_turn), sub(ankle, top))
    far = min(math.sqrt(dot(way, way)), (THIGH + SHIN) * .9995)
    far = max(far, .2)
    bend = math.acos(max(-1, min(1, (THIGH**2 + SHIN**2 - far**2) / (2*THIGH*SHIN))))
    lean = math.acos(max(-1, min(1, (THIGH**2 + far**2 - SHIN**2) / (2*THIGH*far))))
    # The leg points down; first to the front or back, then to the side.
    ahead = math.atan2(-way[2], -way[1])
    aside = math.asin(max(-1, min(1, way[0] / max(far, 1e-6))))
    thigh = qmul(axis([0, 0, 1], math.degrees(aside)), axis([1, 0, 0], math.degrees(ahead + lean)))
    shin = axis([1, 0, 0], -math.degrees(math.pi - bend))
    # The foot is told how it stands in the world.
    above = qmul(hip_turn, qmul(thigh, shin))
    foot = qmul(conj(above), qmul(axis([0, 1, 0], -out*x), axis([1, 0, 0], -pitch)))
    return {'Thigh'+s: thigh, 'Shin'+s: shin, 'Foot'+s: foot, 'Toe'+s: axis([1, 0, 0], toe)}


def conj(q): return [-q[0], -q[1], -q[2], q[3]]
def rotate(q, v):
    t = mul(cross(q[:3], v), 2)
    return add(add(v, mul(t, q[3])), cross(q[:3], t))


def smooth(t):
    t = max(0.0, min(1.0, t))
    return t*t*(3 - 2*t)


def curve(t, keys):
    """Smooth between (time, value) keys; the first and the last are held."""
    if t <= keys[0][0]:
        return keys[0][1]
    for i in range(len(keys) - 1):
        (a, x), (b, y) = keys[i], keys[i+1]
        if t <= b:
            def slope(j):
                if j <= 0 or j >= len(keys) - 1:
                    return 0.0
                return (keys[j+1][1] - keys[j-1][1]) / (keys[j+1][0] - keys[j-1][0])
            h = b - a
            u = (t - a) / h
            return ((2*u**3 - 3*u*u + 1)*x + (u**3 - 2*u*u + u)*h*slope(i)
                    + (3*u*u - 2*u**3)*y + (u**3 - u*u)*h*slope(i+1))
    return keys[-1][1]


def cycle(t, keys):
    """The same for a movement that begins again at 1."""
    t %= 1.0
    wide = [(a - 1, v) for a, v in keys] + keys + [(a + 1, v) for a, v in keys]
    return curve(t, wide)


ANKLE = HIP_Y - THIGH - SHIN


def fingers(s, x, curl, thumb=15):
    out = {}
    for f in range(4):
        for k in range(3):
            out[f'Finger{f}{k}{s}'] = axis([0, 0, 1], -x * curl * [.7, 1, .8][k] * (1 + .12*f))
    for k in range(3):
        out[f'Thumb{k}{s}'] = axis([1, 0, 0], -thumb * [.2, .6, .8][k])
    return out


def arm(s, x, swing, away, elbow, twist=0.0, hand=0.0, curl=22, thumb=15):
    """Swing to the front, away from the body, the bend of the elbow, in degrees."""
    out = {'Arm'+s: qmul(axis([1, 0, 0], swing), qmul(axis([0, 0, 1], x*away), axis([0, 1, 0], x*twist))),
           'Elbow'+s: axis([1, 0, 0], elbow), 'Hand'+s: axis([0, 0, 1], -x*hand)}
    out.update(fingers(s, x, curl, thumb))
    return out


def gait(t, speed, length, stand, lift, low, bounce, lean, swing, elbow, curl, is_run):
    """One second step of walking or running. `stand` is the part in which a foot is down."""
    stride = speed * length
    hips_turn = 6 if not is_run else 9
    drop = 3.5 if not is_run else 4
    # Lowest just after a foot comes down in a walk, highest in the air in a run.
    phase = .5*stand if is_run else .10
    y = .97 - low + bounce * -math.cos(2*TAU*(t - phase))
    sway = (.022 if not is_run else .012) * math.sin(TAU*(t - .0) )
    turn = hips_turn * math.cos(TAU*t)
    hips = [-sway, y, 0]
    pose = {}
    q = euler(-lean*.35, -turn, -drop * math.sin(TAU*t) * .8)
    pose['Hips'] = q
    for s, x, off in (('L', -1, 0.0), ('R', 1, .5)):
        p = (t + off) % 1.0
        half = stride * stand / 2
        front = half * (1.0 if not is_run else .78)
        if p < stand:
            u = p / stand
            z = -front + stride * p
            # Heel first, then flat, then over the toes.
            if is_run:
                pitch = curve(u, [(0, -4), (.18, 0), (.5, 0), (1, 48)])
            else:
                pitch = curve(u, [(0, -20), (.16, 0), (.58, 0), (1, 42)])
            up = 0.0
        else:
            u = (p - stand) / (1 - stand)
            start, end = -front + stride * stand, -front
            # It leaves and comes back as fast as the ground goes by.
            v = stride * (1 - stand)
            z = ((2*u**3 - 3*u*u + 1)*start + (u**3 - 2*u*u + u)*v + (3*u*u - 2*u**3)*end + (u**3 - u*u)*v)
            if is_run:
                pitch = curve(u, [(0, 48), (.25, 78), (.65, 18), (1, -4)])
                up = lift * math.sin(math.pi * u**.8) ** 1.3
            else:
                pitch = curve(u, [(0, 42), (.25, 46), (.65, -6), (1, -20)])
                up = lift * math.sin(math.pi * u**.75) ** 1.5
        # The foot turns over its heel or over its ball, and that point stays on the ground.
        a = math.radians(pitch)
        ball = [0, -(ANKLE - .012), -.12] if pitch > 0 else [0, -(ANKLE - .004), .055]
        c, sn = math.cos(-a), math.sin(-a)
        turned = [0, ball[1]*c - ball[2]*sn, ball[1]*sn + ball[2]*c]
        ankle = [(.078 if not is_run else .055)*x, ANKLE + up - (turned[1] - ball[1]), z - (turned[2] - ball[2])]
        toe = max(0.0, pitch) * (1.0 if p < stand else max(0.0, 1 - 3*(p - stand)/(1 - stand)))
        pose.update(leg(s, x, hips, q, ankle, pitch, min(toe, 45), 5))
        # Arms go against the legs, a little late.
        w = math.cos(TAU*(p - .04))
        bend = elbow + (12 if not is_run else 14) * -w
        pose.update(arm(s, x, -swing * w + (2 if not is_run else 6), 7 if not is_run else 11, bend,
                        twist=0 if not is_run else 12, curl=curl))
        pose['Shoulder'+s] = euler(0, x * 3 * -w * x, 0)
    pose['Spine'] = euler(-lean*.35, turn*.9, drop * math.sin(TAU*t) * .6)
    pose['Chest'] = euler(-lean*.30, turn*1.1, drop * math.sin(TAU*t) * .3)
    pose['Neck'] = euler(lean*.35, -turn*.5, 0)
    pose['Head'] = euler(lean*.45 + 1.0*math.cos(2*TAU*(t-.15)), -turn*.5, 0)
    return pose, hips


def standing(t, hips=None, q=None, wide=.115):
    hips = hips or [0, .955, 0]
    q = q or euler()
    pose = {'Hips': q}
    for s, x in (('L', -1), ('R', 1)):
        pose.update(leg(s, x, hips, q, [wide*x, ANKLE, -.01 + .03*x], 0, 0, 9))
    return pose, hips


def idle(t):
    b = math.sin(TAU*2*t)
    w = math.sin(TAU*t)
    pose, hips = standing(t, [.014*w, .964 + .002*b, 0], euler(0, 2*w, 1.2*w))
    pose['Spine'] = euler(-1 + .6*b, 0, -.8*w)
    pose['Chest'] = euler(-1 + 1.2*b, -1.5*w, -.4*w)
    pose['Neck'] = euler(1, 2*math.sin(TAU*t + 1), 0)
    pose['Head'] = euler(1 - .8*b, 5*math.sin(TAU*t + 1.4), 1.0*w)
    for s, x in (('L', -1), ('R', 1)):
        pose['Shoulder'+s] = euler(0, 0, x*(.8*b))
        pose.update(arm(s, x, 1 + 1.5*math.sin(TAU*t + .8*x), 7 + .8*b, 14 + 2*b, twist=6, curl=24 + 2*b))
    return pose, hips


def wave(t):
    pose, hips = idle(0)
    u = curve(t, [(0, 0), (.18, 1), (.82, 1), (1, 0)])
    beat = math.sin(TAU*4*(t - .18)) * smooth((t - .14)/.08) * smooth((.86 - t)/.08)
    up = arm('R', 1, 10, 74, 6, twist=-90, curl=4, thumb=2)
    up['ElbowR'] = axis([1, 0, 0], 88 + 24*beat)
    up['HandR'] = axis([1, 0, 0], 12*beat)
    for k, v in up.items():
        pose[k] = slerp(pose[k], v, u)
    pose['ShoulderR'] = euler(0, 0, 14*u)
    pose['Chest'] = euler(-1, 0, 3*u)
    pose['Head'] = euler(1 - 2*u, -4*u, -5*u)
    return pose, hips


def slerp(a, b, t):
    d = dot(a, b)
    if d < 0:
        b, d = mul(b, -1), -d
    if d > .9995:
        return norm(add(mul(a, 1-t), mul(b, t)))
    o = math.acos(d)
    return add(mul(a, math.sin((1-t)*o)/math.sin(o)), mul(b, math.sin(t*o)/math.sin(o)))


def attack(t):
    """Swings the right fist from behind over to the front and left."""
    # Back until .34, the blow until .5, then home.
    turn = curve(t, [(0, 0), (.30, -38), (.38, -34), (.50, 42), (.62, 46), (1, 0)])
    down = curve(t, [(0, 0), (.3, .02), (.5, .10), (.62, .09), (1, 0)])
    ahead = curve(t, [(0, 0), (.3, .05), (.5, -.13), (.62, -.12), (1, 0)])
    q = euler(curve(t, [(0, 0), (.3, 2), (.5, -10), (1, 0)]), turn*.45, 0)
    hips = [0, .964 - down, ahead]
    pose = {'Hips': q}
    step = smooth((t - .30)/.14) * (1 - smooth((t - .72)/.22))
    lift = .07 * math.sin(math.pi*min(1, max(0, (t-.30)/.14))) + .05*math.sin(math.pi*min(1, max(0, (t-.72)/.22)))
    pose.update(leg('L', -1, hips, q, [-.115, ANKLE + lift, -.04 - .30*step], 0, 0, 9))
    pose.update(leg('R', 1, hips, q, [.115, ANKLE, .02], 0, 0, 14))
    pose['Spine'] = euler(-6*smooth(t/.5)*(1-smooth((t-.6)/.4)), turn*.25, 0)
    pose['Chest'] = euler(0, turn*.35, 0)
    pose['Head'] = euler(0, -turn*.6, 0)
    pose['Neck'] = euler(0, -turn*.35, 0)
    home, _ = idle(0)
    fight = smooth(t/.2) * (1 - smooth((t - .7)/.3))
    swing = curve(t, [(0, 0), (.30, 30), (.36, 40), (.50, 84), (.62, 62), (1, 0)])
    away = curve(t, [(0, 7), (.30, 92), (.38, 88), (.50, 12), (.62, -22), (1, 7)])
    bend = curve(t, [(0, 14), (.30, 98), (.38, 86), (.50, 22), (.62, 45), (1, 14)])
    right = arm('R', 1, swing, away, bend, curl=70, thumb=40)
    left = arm('L', -1, 38, 14, 96, curl=70, thumb=40)
    for k, v in {**right, **left}.items():
        pose[k] = slerp(home[k], v, fight)
    pose['ShoulderR'] = euler(0, turn*.25, 0)
    pose['ShoulderL'] = euler()
    return pose, hips


def jump(t):
    """Down, up, in the air, and landing. The way up is left to the game."""
    low = curve(t, [(0, 0), (.22, .20), (.36, -.02), (.62, .0), (.78, .20), (1, 0)])
    air = smooth((t - .30)/.10) * (1 - smooth((t - .62)/.10))
    q = euler(curve(t, [(0, 0), (.22, -26), (.36, -4), (.62, -8), (.78, -24), (1, 0)]))
    hips = [0, .964 - low, curve(t, [(0, 0), (.22, .05), (.4, 0), (.78, .04), (1, 0)])]
    pose = {'Hips': q}
    for s, x in (('L', -1), ('R', 1)):
        pose.update(leg(s, x, hips, q, [.115*x, ANKLE + air*(.17 + .04*x), -.01 + .03*x + .06*air], 34*air, 0, 9))
        swing = curve(t, [(0, 1), (.22, -48), (.38, 120), (.62, 70), (.8, 10), (1, 1)])
        pose.update(arm(s, x, swing, 9 + 18*air, 14 + 26*air, twist=6, curl=24))
    pose['Spine'] = euler(-4*smooth(low/.2), 0, 0)
    pose['Chest'] = euler(-2, 0, 0)
    pose['Head'] = euler(14*smooth(low/.2), 0, 0)
    return pose, hips


def dance(t):
    b = math.sin(TAU*4*t)
    w = math.sin(TAU*2*t)
    q = euler(0, 10*w, 7*w)
    hips = [.045*w, .925 - .022*abs(b), 0]
    pose, _ = standing(t, hips, q, .15)
    pose['Spine'] = euler(-3, 0, -8*w)
    pose['Chest'] = euler(-2 + 3*b, -12*w, -5*w)
    pose['Neck'] = euler(2*b, 0, 4*w)
    pose['Head'] = euler(3*b, 8*w, 5*w)
    for s, x in (('L', -1), ('R', 1)):
        up = .5 + .5*math.sin(TAU*2*t + (0 if x > 0 else math.pi))
        pose.update(arm(s, x, 35 + 55*up, 24 + 22*up, 85 - 25*up + 8*b, twist=10, curl=45))
        pose['Shoulder'+s] = euler(0, 0, x*8*up)
    return pose, hips


CLIPS = [
    ('Idle', 4.0, 24, idle),
    ('Walk', 1.06, 32, lambda t: gait(t, 1.45, 1.06, .61, .055, .035, .016, 4, 23, 20, 28, False)),
    ('Run', .70, 28, lambda t: gait(t, 4.6, .70, .32, .17, .075, .034, 13, 46, 84, 62, True)),
    ('Attack', .95, 38, attack),
    ('Wave', 2.4, 56, wave),
    ('Jump', .95, 34, jump),
    ('Dance', 2.0, 48, dance),
]


def main(path):
    build()
    blob = bytearray()
    views, accessors = [], []

    def store(values, kind, code, component, bounds=False, target=None):
        while len(blob) % 4:
            blob.append(0)
        start = len(blob)
        flat = [v for row in values for v in (row if isinstance(row, (list, tuple)) else [row])]
        blob.extend(struct.pack(f'<{len(flat)}{code}', *flat))
        view = {'buffer': 0, 'byteOffset': start, 'byteLength': len(blob) - start}
        if target:
            view['target'] = target
        views.append(view)
        accessor = {'bufferView': len(views) - 1, 'componentType': component, 'count': len(values), 'type': kind}
        if bounds:
            rows = [v if isinstance(v, (list, tuple)) else [v] for v in values]
            accessor['min'] = [struct.unpack('<f', struct.pack('<f', min(c)))[0] for c in zip(*rows)]
            accessor['max'] = [struct.unpack('<f', struct.pack('<f', max(c)))[0] for c in zip(*rows)]
        accessors.append(accessor)
        return len(accessors) - 1

    primitives, materials = [], []
    for name, (color, rough) in MATERIALS.items():
        part = PARTS[name]
        materials.append({'name': name, 'pbrMetallicRoughness': {'baseColorFactor': color + [1], 'metallicFactor': 0, 'roughnessFactor': rough}})
        primitives.append({'material': len(materials) - 1, 'indices': store(part['i'], 'SCALAR', 'H', 5123, target=34963), 'attributes': {
            'POSITION': store(part['p'], 'VEC3', 'f', 5126, True, 34962), 'NORMAL': store(part['n'], 'VEC3', 'f', 5126, target=34962),
            'JOINTS_0': store(part['j'], 'VEC4', 'B', 5121, target=34962), 'WEIGHTS_0': store(part['w'], 'VEC4', 'f', 5126, target=34962)}})
    nodes = []
    for name in JOINTS:
        above = PARENT[name]
        way = sub(PLACE[name], PLACE[above]) if above else PLACE[name]
        node = {'name': name, 'translation': way}
        children = [JOINTS.index(c) for c in JOINTS if PARENT[c] == name]
        if children:
            node['children'] = children
        nodes.append(node)
    binds = store([[1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0] + mul(PLACE[n], -1) + [1] for n in JOINTS], 'MAT4', 'f', 5126)
    nodes.append({'name': 'Figure', 'mesh': 0, 'skin': 0})
    animations = []
    for name, length, steps, move in CLIPS:
        times = store([length * i / steps for i in range(steps + 1)], 'SCALAR', 'f', 5126, True)
        poses = [move(i / steps) for i in range(steps + 1)]
        samplers, channels = [], []
        for i, j in enumerate(JOINTS):
            if not any(j in p for p, _ in poses):
                continue
            samplers.append({'input': times, 'output': store([p.get(j, [0, 0, 0, 1]) for p, _ in poses], 'VEC4', 'f', 5126)})
            channels.append({'sampler': len(samplers) - 1, 'target': {'node': i, 'path': 'rotation'}})
        samplers.append({'input': times, 'output': store([h for _, h in poses], 'VEC3', 'f', 5126)})
        channels.append({'sampler': len(samplers) - 1, 'target': {'node': JOINTS.index('Hips'), 'path': 'translation'}})
        animations.append({'name': name, 'samplers': samplers, 'channels': channels})
    while len(blob) % 4:
        blob.append(0)
    text = json.dumps({'asset': {'version': '2.0', 'generator': 'figure.py of Astra Engine'}, 'scene': 0,
        'scenes': [{'nodes': [0, len(nodes) - 1]}], 'nodes': nodes, 'meshes': [{'name': 'Figure', 'primitives': primitives}],
        'skins': [{'joints': list(range(len(JOINTS))), 'inverseBindMatrices': binds, 'skeleton': 0}], 'materials': materials,
        'animations': animations, 'accessors': accessors, 'bufferViews': views, 'buffers': [{'byteLength': len(blob)}]},
        separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    with open(path, 'wb') as file:
        file.write(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(blob)))
        file.write(struct.pack('<II', len(text), 0x4E4F534A) + text)
        file.write(struct.pack('<II', len(blob), 0x004E4942) + bytes(blob))
    print(len(JOINTS), 'joints,', sum(len(p['i']) for p in PARTS.values()) // 3, 'triangles,', 28 + len(text) + len(blob), 'bytes')


main(sys.argv[1])
