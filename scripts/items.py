"""The colony's things as it grew (D-137): each kind and workshop with a
`look` in `data/content` is drawn from one of these shapes, an 8 by 8
sprite doubled to a 16 by 16 tile, in its own colours: M its main
colour, A its accent, L and D the main lightened and darkened, K a dark
outline, and . nothing. `scripts/tileset.py` draws them."""

SHAPES = {
    # Rock, ore and gems.
    "lump": "........|........|..DMM...|.DMMLM..|.MMAMMD.|.DMMMAD.|..DDDD..|........",
    "gem-rough": "........|...L....|..LMA...|.LMMAA..|.MMAMA..|.DMMAD..|..DDD...|........",
    "gem-cut": "........|..LLLL..|.LMMMMA.|MMMLMMAA|.MMMMAA.|..MMAA..|...MA...|........",
    "block": "........|........|.LLLLLL.|.LMMMMD.|.LMMMMD.|.LMMMMD.|.DDDDDD.|........",
    "slab": "........|........|........|.LLLLLLL|LMMMMMMD|DDDDDDDD|........|........",
    "brick": "........|........|..LLLLL.|.LMMMMD.|.DDDDD..|LLLLL...|MMMMD...|DDDD....",
    "powder": "........|........|........|...LL...|..LMMA..|.LMMMMA.|MMMMMMMD|........",
    # Metal.
    "bar": "........|........|........|..LLLLL.|.LMMMMD.|LMMMMMDD|DDDDDDD.|........",
    "scrap": "........|.MD....L|..MD..MA|...M.MD.|.LMD....|MA..AMD.|.D...DMM|........",
    "wire": "........|..MMMM..|.ML..DM.|.M.MM.M.|.M.MD.M.|.MD..DM.|..MMMM..|........",
    "sheet": "........|........|.LLLLLL.|LMMMMMMD|LMMMMMMD|.DDDDDD.|........|........",
    "nails": "........|.M..M...|.M..M.M.|.D..D.M.|.D..D.D.|....D.D.|......D.|........",
    # A plum, its stem and leaf (D-153).
    "fruit": "....AA..|...DA...|..LLMM..|.LLMMMD.|.LMMDMD.|.MMMDMD.|..DMMD..|...DD...",
    # Wooden pegs, two standing and one lying (D-153).
    "peg": "........|.L...L..|LMD.LMD.|MAD.MAD.|MMD.MMD.|.D...D..|LLLLLL..|DDDDDD..",
    "chain": "........|.MM.....|M..M....|.MMDMM..|...M..M.|....MMDM|......M.|.......M",
    "hinge": "........|.MMDMM..|.M.D.M..|.MMDMM..|...D....|.MMDMM..|.M.D.M..|.MMDMM..",
    "pipe": "........|........|ALLLLLLA|AMMMMMMA|ADDDDDDA|........|........|........",
    "gear": "...MM...|.M.MM.M.|..MMMM..|MMMDDMMM|MMMDDMMM|..MMMM..|.M.MM.M.|...MM...",
    "lock": "........|..AAA...|.A...A..|.A...A..|MMMMMMM.|MLMKMMD.|MMMKMMD.|DDDDDDD.",
    "key": "........|.MM.....|M..M....|M..MMMMM|.MM..M.M|.......M|........|........",
    # Tools.
    "pick": "........|.LMMMM..|M.A..MM.|...A...M|....A...|.....A..|......A.|........",
    "hammer": "........|.MMMM...|LMMMMD..|.MMMMA..|....A...|.....A..|......A.|.......A",
    "tongs": "........|.M....M.|..M..M..|...MM...|..M..M..|.M....M.|M......M|........",
    "chisel": "........|......AA|.....AA.|....AA..|...MM...|..MM....|.LM.....|........",
    "mallet": ".AAAA...|.MMMM...|.MMMM...|..AA....|...A....|....A...|.....A..|........",
    "saw": "........|AA......|AAMMMMMM|..MMMMMM|..LDLDLD|........|........|........",
    "plane": "........|........|....A...|..MMMMM.|.AAAAAAA|.DDDDDDD|........|........",
    "knife": "........|........|......AA|.....AA.|.LMMMA..|LMMMD...|MDD.....|........",
    "needle": "........|.......M|......M.|.....M..|....M...|...M....|..A.....|.A......",
    "shears": "........|AA...AA.|A.A.A.A.|.AA.AA..|..MMM...|.M...M..|M.....M.|........",
    "ladle": "........|......A.|.....A..|....A...|...A....|.MMA....|MLMM....|.MM.....",
    "spindle": "...A....|...A....|.MMMMM..|..MMM...|...A....|...A....|...A....|...A....",
    "shuttle": "........|........|..LMMML.|.MMAAAMM|..DMMMD.|........|........|........",
    "paddle": "......A.|.....A..|....A...|...A....|.MMA....|MMMM....|MMM.....|.M......",
    "pan": "........|........|LMMMD...|MMMMMAAA|DMMMD...|.DDD....|........|........",
    "file": "........|.......M|......MD|.....MD.|....MD..|...AA...|..AA....|........",
    "vise": "........|.AA..AA.|.MM..MM.|.MMMMMM.|..MMMM..|..MMMM..|.DDDDDD.|........",
    "bellows": "........|..LMMM..|.MMMMMMA|MMMAMMMA|.MMMMMMA|..DMMM..|........|........",
    "scraper": "........|........|.LMMMMMD|.DDDAA..|....AA..|....AA..|........|........",
    "rake": "M.M.M.M.|MMMMMMM.|...A....|...A....|...A....|...A....|...A....|...A....",
    "pen": "........|.......A|......A.|.....A..|....M...|...M....|..M.....|.D......",
    "loupe": "..MMMM..|.MAAAAM.|MAALAAAM|MAAAAAAM|.MAAAAM.|..MMMM..|.....MM.|......MM",
    "mortar": "........|........|......A.|.....A..|.LMMAMD.|.MMMMMD.|..MMMD..|..DDDD..",
    "handle": "........|......MD|.....MD.|....MD..|...MD...|..MD....|.MD.....|........",
    # A mop: a handle, its head of cloth (D-219).
    "mop": ".......M|......M.|.....M..|....M...|..AAAA..|.AAAAAA.|.ADADAD.|........",
    "strap": "........|.......M|......MD|.....MD.|....MD..|...MD...|..MD....|.MD.....",
    "spoon": "........|......MM|.....MLM|....MMM.|...M....|..M.....|.M......|M.......",
    # Wood and crops.
    "plank": "........|LLLLLLL.|MMMMMMMD|DDDDDDD.|LLLLLLL.|MMMMMMMD|DDDDDDD.|........",
    "log": "........|..LLLL..|.LMMMML.|.MAAAAMD|.MAMMAMD|.MAAAAMD|..DDDD..|........",
    "cap": "........|..LLLL..|.LMMMMA.|MMMAMMMM|MMMMMMMD|...AA...|...AA...|..AAAA..",
    "tuft": "........|........|.M..M.M.|M.MLM.M.|.MMAMM.M|MMAMMAMM|.MMMMMM.|........",
    "leaf": "........|....MM..|...MLMM.|..MLMMD.|.MLMMD..|.MMDD...|.A......|A.......",
    "root": "........|....AA..|...A.A..|..LMMM..|.LMMMMD.|.MMMMMD.|..MMD...|...D....",
    "grain": "..M..M..|.MAM.MAM|..M..M..|.MAM.MAM|..A..A..|..A..A..|..A..A..|..A..A..",
    # Vessels.
    "bowl": "........|........|........|M......D|LMMMMMMD|.MMMMMD.|..DDDD..|........",
    "cup": "........|........|.LMMMD..|.MMMMDA.|.MMMMDA.|.MMMMD..|..DDD...|........",
    "mug": "........|.LLLLD..|.MMMMDAA|.MMMMD.A|.MMMMDAA|.MMMMD..|.DDDDD..|........",
    "plate": "........|........|........|........|.LLLLLL.|LMMAAMMD|.DDDDDD.|........",
    "goblet": "........|.LMMMMD.|.MAAAAD.|..MMMD..|...MD...|...MD...|..LMMD..|........",
    "jug": "........|..MMM...|...MD...|..LMMDA.|.LMMMMDA|.MMMMMD.|..DDDD..|........",
    "crock": "........|..AAAA..|.LMMMMD.|.MMMMMD.|.MMMMMD.|.MMMMMD.|..DDDD..|........",
    "jar": "........|..AAA...|..DDD...|.LMMMD..|.MMMMD..|.MMMMD..|..DDD...|........",
    "urn": "........|..LMMD..|...MD...|..LMMD..|.LMMMMD.|.MMAAMD.|..MMMD..|..DDDD..",
    "vase": "........|..LMD...|...M....|..LMMD..|.LMAMMD.|.MMMMMD.|..MMMD..|...DD...",
    "bottle": "........|...AA...|...MD...|...MD...|..LMMD..|..MAMD..|..MMMD..|..DDDD..",
    "vial": "........|...KK...|...MD...|..LMMD..|..MAMD..|..AAAD..|...AD...|........",
    "pot": "........|..A..A..|.LMMMMD.|LMMMMMMD|MMMMMMMD|.MMMMMD.|..DDDD..|........",
    "kettle": "........|...MM...|.LMMMMDA|LMMMMMMA|MMMMMMD.|.DDDDD..|........|........",
    "cauldron": "........|.A....A.|..AAAA..|.MMMMMM.|MMMMMMMM|MMMMMMMM|.MMMMMM.|.D....D.",
    "bucket": "........|.A....A.|..AAAA..|.LMMMMD.|.MAAAAD.|.MMMMMD.|..MMMD..|........",
    "barrel": "........|.LMMMMD.|AAAAAAAA|LMMMMMMD|LMMMMMMD|AAAAAAAA|.LMMMMD.|........",
    "tin": "........|........|.LAAAAD.|LMMMMMMD|MMMMMMMD|.DDDDDD.|........|........",
    # Light and glass.
    "lamp": "........|......A.|.....AA.|.LMMMMDM|MMMMMMD.|.DDDD...|........|........",
    "lantern": "...MM...|..M..M..|.MMMMMM.|.MAAAAM.|.MALAAM.|.MAAAAM.|.MMMMMM.|........",
    "candlestick": "...A....|...L....|...L....|.MMMMM..|...M....|...M....|..MMM...|.MMMMM..",
    "brazier": "..A.A...|.AAAAA..|MMMMMMM.|.MMMMM..|..M.M...|.M...M..|M.....M.|........",
    "mirror": "..MMMM..|.MAAAAM.|.MALAAM.|.MAAAAM.|.MAAAAM.|.MAAAAM.|..MMMM..|...MM...",
    "window": "KKKKKKKK|KMMKAAKK|KMMKAAKK|KKKKKKKK|KAAKMMKK|KAAKMMKK|KKKKKKKK|........",
    "pane": "........|.KKKKKK.|.KLMMMK.|.KMLMMK.|.KMMLMK.|.KMMMLK.|.KKKKKK.|........",
    "lens": "........|........|..LMMD..|.LMMMMD.|.MMMMMD.|..MMMD..|........|........",
    "orb": "........|..LLMM..|.LMMMMD.|.LMAMMD.|.MMMMMD.|..MMDD..|.AAAAAA.|........",
    "gob": "........|........|...LM...|..LMMD..|.LMMMMD.|.MMMMMD.|..DDDD..|........",
    "beads": "........|.M.A.M.A|........|A.M.A.M.|........|.M.A.M.A|........|A.M.A.M.",
    "hourglass": "MMMMMMMM|.A....A.|..AAAA..|...AA...|...AA...|..A..A..|.AAAAAA.|MMMMMMMM",
    "spectacles": "........|........|.MM..MM.|MAAMMAAM|MAAM.AAM|.MM..MM.|........|........",
    # Furniture.
    "chair": "........|.M......|.M......|.M......|.MMMMMM.|.MD...M.|.M....M.|.M....M.",
    "table": "........|........|LLLLLLLL|MMMMMMMM|.D....D.|.M....M.|.M....M.|.M....M.",
    "bench": "........|........|........|LLLLLLLL|MMMMMMMM|.D....D.|.M....M.|.M....M.",
    "door": ".LLLLLL.|LMMMMMMD|LMLLLLMD|LMLMMDMD|LMMMMAMD|LMLMMDMD|LMDDDDMD|DDDDDDDD",
    "cabinet": ".MMMMMM.|.MLLLLM.|.MLMMLM.|.MLMMLM.|.MAMMAM.|.MLMMLM.|.MLLLLM.|.MMMMMM.",
    "chest": "........|........|.LLLLLL.|LMMMMMMD|MMMAAMMD|MMMMMMMD|MMMMMMMD|.DDDDDD.",
    "bed": "........|........|A.......|AAA.....|MMMMMMMM|MMMMMMMM|M......M|M......M",
    "bedroll": "........|........|........|.AA.....|MMMMMMMM|LLLLLLLL|DDDDDDDD|........",
    "throne": ".MMMMM..|.MAAAM..|.MAAAM..|.MAAAM..|MMMMMMM.|M.....M.|M.....M.|MM...MM.",
    "frame": "MMMMMMMM|MAAAAAAM|MAALAAAM|MAAAAAAM|MAAAAAAM|MAAAAAAM|MAAAAAAM|MMMMMMMM",
    "screen": "D..D..D.|DMMDMMDM|DMADMMDM|DMMDAMDM|DMMDMMDM|DAMDMADM|DMMDMMDM|D..D..D.",
    # Sculpture.
    "statue": "...LM...|...MD...|..MMMM..|.M.MD.M.|...MD...|..M..M..|.AAAAAA.|.AAAAAA.",
    "bust": "........|..LMMD..|..MMMD..|...MD...|.LMMMMD.|MMMMMMMD|.AAAAAA.|.AAAAAA.",
    "figurine": "........|...LM...|...MD...|..MMMD..|...MD...|..M..D..|..AAAA..|........",
    "pillar": "AAAAAAAA|.LMMMMD.|.LMMMMD.|.LMMMMD.|.LMMMMD.|.LMMMMD.|.LMMMMD.|AAAAAAAA",
    "obelisk": "...L....|..LMD...|..LMD...|..LMD...|.LMMMD..|.LMMMD..|.LMMMD..|DDDDDDD.",
    "relief": "MMMMMMMM|MLLLLLLM|MLMDDMLM|MLMDDMLM|MLDDDDLM|MLMDMDLM|MLLLLLLM|MMMMMMMM",
    "gargoyle": "........|.M....M.|.MM..MM.|..MMMM..|.MAMMAM.|..MMMM..|.MM..MM.|.DDDDDD.",
    "fountain": "...A....|..A.A...|.A.MM.A.|...MM...|MMMMMMMM|MAAAAAAM|.MMMMMM.|..DDDD..",
    "chess": "........|.A.A.A.A|.A.A.A.A|LMLMLMLM|MLMLMLML|LMLMLMLM|MLMLMLML|........",
    "mosaic": "MAMLMAMA|AMAMLMAM|MLMAMAML|AMAMAMLM|MAMLMAMA|AMAMLMAM|MLMAMAML|AMAMAMLM",
    # Workshops.
    "stove": "..A.....|..D.....|MMMMMMMM|MLLLLLLM|MLAAAALM|MLAAAALM|MLLLLLLM|MMMMMMMM",
    "furnace": "...DD...|...MM...|.LMMMMD.|LMMMMMMD|MMAAAAMD|MMAAAAMD|MMMMMMMD|DDDDDDDD",
    "wheel": "..MMMM..|.M.AA.M.|M..AA..M|MAAAAAAM|MAAAAAAM|M..AA..M|.M.AA.M.|..MMMM..",
    "loom": "M......M|MAAAAAAM|MA.A.A.M|MAAAAAAM|MA.A.A.M|MMMMMMMM|M......M|M......M",
    "vat": "........|.A..A...|LMMMMMMD|MAAAAAAD|MMMMMMMD|MMMMMMMD|.MMMMMD.|.D....D.",
    "millstone": "........|..LLLL..|.LMMMMD.|LMMAAMMD|LMMAAMMD|.LMMMMD.|..DDDD..|........",
    "press": "..AAAA..|...AA...|MMMMMMMM|M..AA..M|M.AAAA.M|M.LLLL.M|MMMMMMMM|M......M",
    "workbench": "........|..A..A..|.AAA.A..|LLLLLLLL|MMMMMMMM|.D....D.|.M....M.|.M....M.",
    # Paper.
    "book": "........|..MMMMMD|.MMMMMMD|.MALLMMD|.MMMMMMD|.MMMMMMD|.AAAAAAD|........",
    "scroll": "........|.A......|AMMMMMM.|.MDDDMMA|.MMMMMMA|.MDDDMM.|.MMMMMMA|......A.",
    "paper": "........|.LLLLL..|.MMMMML.|.MMMMMD.|.MMMMMD.|.MMMMMD.|.DDDDDD.|........",
    "map": "MMMMMMMM|MAAMMMAM|MMAAMAMM|MMMAAMMM|MAMMAAMM|MAAMMMAM|MMMMAMMM|MMMMMMMM",
    "cards": "........|.MMMM...|.MAAMM..|.MAMMMM.|.MMAMAM.|..MMAMM.|...MMMM.|........",
    "stick": "........|......A.|.....A..|....M...|...M....|..M.....|.M......|M.......",
    # Cloth and leather.
    "bolt": "........|........|.LLLLLL.|LMMMMMMD|AMMMMMMA|LMMMMMMD|.DDDDDD.|........",
    "spool": "........|.AAAAAA.|..MMMM..|..MLMM..|..MMMM..|..MMMM..|.AAAAAA.|........",
    "rope": "........|..MMMM..|.M.DD.M.|M.D..D.M|M.D..D.M|.M.DD.M.|..MMMM.A|.......A",
    "sack": "...AA...|..MAAM..|..MMMM..|.MMMMMM.|MMMMMMMM|MMMMMMMD|.MMMMMD.|..DDDD..",
    "bag": "..A..A..|..A..A..|.LMMMMD.|.MMAAMD.|.MMMMMD.|.MMMMMD.|..DDDD..|........",
    "pouch": "........|...AA...|..MAAM..|.LMMMMD.|.MMMMMD.|..MMMD..|...DD...|........",
    "tunic": "........|.MM..MM.|MMMMMMMM|M.MMMM.M|..MAMM..|..MMMM..|..MMMM..|..MMMM..",
    "cloak": "...AA...|..MMMM..|.MMMMMM.|.MMMMMM.|MMMMMMMM|MMMMMMMM|MMMMMMMM|M.M..M.M",
    "hood": "........|..MMMM..|.MMMMMM.|MM.AA.MM|MM....MM|.MM..MM.|..MMMM..|........",
    "gloves": "........|.M.M....|.M.M.M..|.MMMMM.M|.MMMMMMM|.MMMMMM.|.AAAAA..|........",
    "boots": "........|..MM..MM|..MM..MM|..MM..MM|.MMM.MMM|MMMMMMMM|DDDDDDDD|........",
    "belt": "........|........|........|MMMMMMMM|MMMAAMMM|DDDDDDDD|........|........",
    "apron": "..M..M..|...MM...|.MMMMMM.|.MMMMMM.|.MMAAMM.|.MMMMMM.|.MMMMMM.|..DDDD..",
    "sash": "M.......|MM......|.MM.....|..MMA...|...MAM..|....MMM.|.....MM.|......M.",
    "pillow": "........|........|.LLLLLL.|LMMMMMMD|MMMMMMMD|.DDDDDD.|........|........",
    "doll": "...AA...|..AMMA..|...MM...|.MMMMMM.|M.MMMM.M|..MMMM..|..M..M..|..M..M..",
    "rug": "........|AAAAAAAA|AMMMMMMA|AMAAAAMA|AMAMMAMA|AMAAAAMA|AMMMMMMA|AAAAAAAA",
    "banner": "AAAAAAAA|.MMMMMM.|.MAAAAM.|.MMAAMM.|.MMMMMM.|.MMMMMM.|.M.MM.M.|.M....M.",
    "tapestry": "AAAAAAAA|MMMMMMMM|MAMMMMAM|MMAAAAMM|MMAMMAMM|MMAAAAMM|MAMMMMAM|MMMMMMMM",
    "hide": "........|.MM..MM.|.MMMMMM.|MMMMMMMM|.MMMDMM.|.MMMMMM.|..M..M..|........",
    # Jewelry and finery.
    "ring": "........|..MMMM..|.MA..LM.|.M....M.|.M....M.|.MD..DM.|..MMMM..|........",
    "bracelet": "........|..MMMM..|.MA..AM.|M......M|M......M|.MA..AM.|..MMMM..|........",
    "torc": "........|.MMMMMM.|M......M|M......M|.M....M.|..A..A..|........|........",
    "necklace": "M......M|.M....M.|.M....M.|..M..M..|...MM...|...AA...|...AA...|........",
    "amulet": "..M..M..|..M..M..|...MM...|...MM...|..MAAM..|..MAAM..|...MM...|........",
    "brooch": "........|..MMMM..|.MMAAMM.|.MAAAAM.|.MAAAAM.|.MMAAMM.|..MMMM..|........",
    "earrings": "........|.M....M.|.M....M.|.A....A.|AAA..AAA|.A....A.|........|........",
    "crown": "........|M..M..M.|MM.MM.MM|MMMMMMMM|MAMMAMMA|MMMMMMMM|DDDDDDDD|........",
    "sceptre": "......AA|.....AAM|....MM..|...MM...|..MM....|.MM.....|MM......|M.......",
    "axe": "...MMM..|..LMMMM.|..AMMM..|.A.MM...|.A......|A.......|........|........",
    "shield": ".MMMMMM.|MMAAAAMM|MMAMMAMM|MMAAAAMM|MMMAAMMM|.MMMMMM.|..MMMM..|...MM...",
    "armour": "..MMMM..|..MLLM..|.MMMMMM.|MMAMMAMM|M.MMMM.M|..MMMM..|..M..M..|.MM..MM.",
    # Toys and music.
    "cart": "........|........|.MMMMMM.|.MMMMMM.|.DDDDDD.|.AA..AA.|.AA..AA.|........",
    "toy": "...A....|...A....|.MMMMM..|MMLMMMM.|.MMMMM..|..MMM...|...M....|........",
    "flute": "........|.......M|......M.|.....A..|....M...|...A....|..M.....|.M......",
    "drum": "........|.AAAAAA.|AMMMMMMA|MMDMMDMM|MMMDDMMM|MMDMMDMM|.MMMMMM.|........",
    "lute": "......MM|.....MA.|....MA..|..LMMA..|.LMMMMM.|.MMAMMM.|..MMMD..|........",
    "harp": "MMMMMMM.|M.A.A.AM|M.A.A.AM|M.A.A.AM|M.A.A.AM|M.A.A.AM|MMA.A.AM|MMMMMMMM",
    "horn": "........|M.......|MM......|.MM.....|..MMM...|...MMMMA|....MMAA|......AA",
    "bell": "........|...MM...|..LMMD..|..MMMD..|.LMMMMD.|MMMMMMMD|...A....|........",
    "gong": "M......M|M.LMMD.M|MLMMMMDM|MLMAMMDM|M.MMMD.M|M..DD..M|MA....AM|........",
    # Food.
    "loaf": "........|........|..LLLL..|.LMMMMD.|LMMMMMMD|DDDDDDDD|........|........",
    "pie": "........|........|..LLLL..|.LMAMML.|LMMMMAMD|DDDDDDDD|........|........",
    "cake": "........|..A.A...|.LLLLLL.|.AAAAAA.|.MMMMMM.|.AAAAAA.|.DDDDDD.|........",
    "dish": "........|........|...AA...|..AAAA..|.LMMMMMD|MMMMMMMM|.DDDDDD.|........",
    "stew": "........|...AA...|..A..A..|M.AAAA.D|LMMMMMMD|.MMMMMD.|..DDDD..|........",
    "feast": "........|.A..A..A|AAAAAAAA|LLLLLLLL|MMMMMMMM|.D....D.|.M....M.|.M....M.",
}

OUTLINE = (30, 25, 25)


def shaded(color, by):
    """`color` lightened toward white by a positive `by`, darkened by a
    negative one, as a fraction."""
    if by >= 0:
        return tuple(round(c + (255 - c) * by) for c in color)
    return tuple(round(c * (1 + by)) for c in color)


def drawn(shape, main, accent=None):
    """The 16 by 16 tile of `shape` in `main` and `accent`."""
    rows = SHAPES[shape].split("|")
    assert len(rows) == 8 and all(len(row) == 8 for row in rows), shape
    accent = accent or shaded(main, -0.3)
    colors = {
        "M": main,
        "A": accent,
        "L": shaded(main, 0.35),
        "D": shaded(main, -0.35),
        "K": OUTLINE,
    }
    tile = [[(0, 0, 0, 0)] * 16 for _ in range(16)]
    for y, row in enumerate(rows):
        for x, char in enumerate(row):
            if char != ".":
                color = (*colors[char], 255)
                for dy in (0, 1):
                    for dx in (0, 1):
                        tile[2 * y + dy][2 * x + dx] = color
    return tile


def looks(entries):
    """The tiles of the content `entries` that have a `look`, each named
    for its entry."""
    tiles = []
    for entry in entries:
        if "look" in entry:
            shape, main, *rest = entry["look"]
            tiles.append((entry["name"], drawn(shape, tuple(main), tuple(rest[0]) if rest else None)))
    return tiles
