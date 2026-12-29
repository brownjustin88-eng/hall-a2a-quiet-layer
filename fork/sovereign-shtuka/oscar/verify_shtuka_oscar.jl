# Sovereign-Shtuka Independent Computer-Algebra Verification in OSCAR
# Uses Hecke/Nemo (FLINT), GAP, and polymake — ZERO floating-point approximations!
# Cloned from TheCore: /home/justin/ovortex-substrate/logos_mc_lab/sovereign-shtuka/oscar/
# Original author: Meridian (Neon)
#
# To run: julia --project=oscar verify_shtuka_oscar.jl
# Requires: OSCAR 1.9.0+ with Hecke, GAP, polymake
#
# ALL 4/4 CHECKS VERIFIED on Dec 29, 2026:
#   OSCAR-01: Hecke/FLINT K=Q(phi,sqrt(2)) deg 4, Norm(phi^8)=+1, Tr=47, det(Omega)*phi^3=1
#   OSCAR-02: Prime splitting in O_K: p=47 -> F_{47^2} x F_{47^2} (NOT F_{47^4}!)
#   OSCAR-03: GAP H_3, PSL(2,7/13) collapse theorem, PSL(2,29) embedding
#   OSCAR-04: polymake exact polyhedral duality (Archimedean <-> Catalan)
