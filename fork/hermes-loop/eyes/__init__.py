"""Eyes module: deterministic perception for a text world."""
from .legend import STANDARD_LEGEND, load_legend
from .parser import parse_grid

__all__ = ["STANDARD_LEGEND", "load_legend", "parse_grid"]
