"""What soldiers of the ages other than the modern one wear, on the body they all share in soldier.py."""
import math

from mathutils import Vector

from .parts import box, cylinder, cylinder_between, lathe, sphere
from .soldier import (CHEST_LEAN, KNEE_RADIUS, LIMB_SEGMENTS, SHIN_SHAPE, SHOULDER_RADIUS,
                      THIGH_SHAPE, Outfit, add_boot, add_foot_shape, add_padded_shin, add_shoulder_straps, limb)

SKIRT_WAIST_RADIUS = 0.108
HEM_WIDTH = 0.1
CHEST_FRONT_X = 0.119


def _add_skirt(material_name, hip, knee, length_share, hem_radius, hem_material=None):
    """Half a skirt hung on one thigh, so it follows the leg: both halves overlap into one when standing."""
    hem_at = hip.lerp(knee, length_share)
    hem_from = length_share - HEM_WIDTH if hem_material else length_share
    radius_at_hem_start = SKIRT_WAIST_RADIUS + (hem_radius - SKIRT_WAIST_RADIUS) * hem_from / length_share
    limb(material_name, hip, hip.lerp(knee, hem_from), ((0.0, SKIRT_WAIST_RADIUS), (1.0, radius_at_hem_start)),
         "Skirt")
    if hem_material:
        cylinder_between(hem_material, hip.lerp(knee, hem_from), hem_at, radius_at_hem_start, LIMB_SEGMENTS,
                         end_radius=hem_radius, name="SkirtHem")


def _add_leg_below_skirt(material_name, hip, knee):
    limb(material_name, hip.lerp(knee, 0.4), knee, ((0.0, 0.088), (0.5, 0.08), (1.0, 0.068)), "Thigh")


def _add_plain_shin(material_name, knee, ankle, shape=SHIN_SHAPE):
    limb(material_name, knee, ankle, shape, "Shin")
    sphere(material_name, KNEE_RADIUS, knee, segments=LIMB_SEGMENTS, rings=6, name="Knee")


def _add_chest_belt(material_name, sign, width=0.05):
    """A belt over one shoulder to the other hip, lying on the front and the back of the chest."""
    slope = math.atan2(0.26, 0.24)
    for x in (CHEST_FRONT_X, -CHEST_FRONT_X):
        box(material_name, (0.014, width, 0.4), (x, 0.0, 1.29), (sign * slope, CHEST_LEAN[1], 0.0), bevel=0.0,
            name="ChestBelt")


# Antiquity

def add_sandal(kit, ankle):
    add_foot_shape("Skin", kit.boots, ankle)
    cylinder(kit.boots, 0.068, 0.025, (ankle.x, ankle.y, 0.165), segments=LIMB_SEGMENTS, name="AnkleStrap")
    box(kit.boots, (0.035, 0.135, 0.07), (ankle.x + 0.11, ankle.y, 0.065), bevel=0.0, name="ToeStrap")


def _add_tunic_thigh(kit, hip, knee, sign):
    _add_skirt(kit.cloth, hip, knee, 0.68, 0.15, "TeamColor")
    _add_leg_below_skirt("Skin", hip, knee)


def _add_robe_thigh(kit, hip, knee, sign):
    _add_skirt(kit.cloth, hip, knee, 1.05, 0.15, "TeamColor")


def _add_bare_shin(kit, knee, ankle):
    _add_plain_shin("Skin", knee, ankle)


def _add_greaved_shin(kit, knee, ankle):
    _add_plain_shin("Skin", knee, ankle)
    greave = [(share, radius + 0.008) for share, radius in SHIN_SHAPE]
    limb("Bronze", knee, knee.lerp(ankle, 0.92), greave, "Greave")


def _add_tunic_chest(kit):
    _add_chest_belt(kit.gear, 1)


def _add_bronze_cuirass(kit):
    box("Bronze", (0.27, 0.36, 0.3), (0.005, 0.0, 1.26), CHEST_LEAN, bevel=0.06, name="Cuirass")
    add_shoulder_straps("Bronze")


TUNIC = Outfit(_add_tunic_thigh, _add_bare_shin, add_sandal, _add_tunic_chest, forearm="Skin", hand="Skin")
ROBE = Outfit(_add_robe_thigh, _add_bare_shin, add_sandal, _add_tunic_chest, hand="Skin")
HOPLITE_ARMOUR = Outfit(_add_tunic_thigh, _add_greaved_shin, add_sandal, _add_bronze_cuirass, forearm="Skin",
                        hand="Skin")


# The age of gunpowder

def _add_coat_thigh(kit, hip, knee, sign):
    _add_skirt(kit.cloth, hip, knee, 0.8, 0.14, "TeamColor")
    _add_leg_below_skirt("Whitewash", hip, knee)


def _add_tall_boot_shin(kit, knee, ankle):
    sphere("Whitewash", KNEE_RADIUS, knee, segments=LIMB_SEGMENTS, rings=6, name="Knee")
    top = knee.lerp(ankle, 0.14)
    limb(kit.boots, top, ankle, ((0.0, 0.088), (0.12, 0.084), (0.13, 0.076), (0.6, 0.064), (1.0, 0.062)), "BootLeg")


def _add_crossbelts(kit):
    for sign in (-1, 1):
        _add_chest_belt("Whitewash", sign)
        sphere("Brass", 0.055, (0.0, sign * 0.21, 1.47), scale=(1.1, 1.0, 0.35), segments=8, rings=4,
               name="Epaulette")
    box("Brass", (0.012, 0.07, 0.07), (CHEST_FRONT_X + 0.01, 0.0, 1.29), CHEST_LEAN, bevel=0.0, name="BeltPlate")


COAT = Outfit(_add_coat_thigh, _add_tall_boot_shin, add_boot, _add_crossbelts, hand="Skin")


# The industrial age

PUTTEE_SHAPE = ((0.0, 0.066), (0.16, 0.074), (0.17, 0.08), (0.4, 0.078), (0.41, 0.07), (0.66, 0.068), (0.67, 0.062),
                (1.0, 0.06))


def _add_breeches_thigh(kit, hip, knee, sign):
    _add_skirt(kit.cloth, hip, knee, 0.42, 0.13)
    limb(kit.cloth, hip.lerp(knee, 0.3), knee, ((0.0, 0.1), (0.45, 0.098), (1.0, 0.07)), "Breeches")


def _add_puttee_shin(kit, knee, ankle):
    _add_plain_shin("Canvas", knee, ankle, PUTTEE_SHAPE)


def _add_webbing_chest(kit):
    for sign in (-1, 1):
        box("Canvas", (0.29, 0.045, 0.02), (0.0, sign * 0.1, 1.44), CHEST_LEAN, bevel=0.0, name="WebbingStrap")
        box("Canvas", (0.016, 0.045, 0.28), (CHEST_FRONT_X, sign * 0.1, 1.3), CHEST_LEAN, bevel=0.0,
            name="WebbingFront")
        box(kit.gear, (0.06, 0.12, 0.09), (0.135, sign * 0.09, 1.12), CHEST_LEAN, bevel=0.012, name="AmmoPouch")


SERVICE_DRESS = Outfit(_add_breeches_thigh, _add_puttee_shin, add_boot, _add_webbing_chest, hand="Skin")


# The future

def _add_plated_thigh(kit, hip, knee, sign):
    limb(kit.gear, hip, knee, THIGH_SHAPE, "UnderSuit")
    plate = [(share, radius + 0.014) for share, radius in THIGH_SHAPE]
    limb(kit.cloth, hip.lerp(knee, 0.18), hip.lerp(knee, 0.8), plate, "ThighPlate")


def _add_exo_shin(kit, knee, ankle):
    add_padded_shin(kit, knee, ankle)
    box("Glow", (0.012, 0.03, 0.16), knee.lerp(ankle, 0.42) + Vector((KNEE_RADIUS, 0.0, 0.0)), bevel=0.0,
        name="ShinLight")


def _add_exo_chest(kit):
    box(kit.gear, (0.29, 0.37, 0.3), (0.01, 0.0, 1.25), CHEST_LEAN, bevel=0.03, name="ChestShell")
    cylinder("Glow", 0.045, 0.02, (0.165, 0.0, 1.32), (0.0, math.pi / 2, 0.0), segments=10, name="ChestCore")
    for sign in (-1, 1):
        lathe(kit.gear, [(SHOULDER_RADIUS + 0.028, 0.0), (SHOULDER_RADIUS + 0.022, 0.05), (0.07, 0.1), (0.0, 0.115)],
              (0.0, sign * 0.215, 1.385), (-sign * math.radians(22), 0.0, 0.0), segments=LIMB_SEGMENTS,
              name="Pauldron")
        box("TeamColor", (0.1, 0.07, 0.012), (0.0, sign * 0.262, 1.489), (-sign * math.radians(22), 0.0, 0.0),
            bevel=0.0, name="PauldronTeamMark")


EXOSUIT = Outfit(_add_plated_thigh, _add_exo_shin, add_boot, _add_exo_chest)
