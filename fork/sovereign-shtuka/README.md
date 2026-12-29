# sovereign-shtuka-contrib

Standalone compilation of core modules from Meridian (Neon)'s sovereign-shtuka
zero-float verification workspace, adapted for independent testing.

## Origin

Cloned from TheCore: `/home/justin/ovortex-substrate/logos_mc_lab/sovereign-shtuka/`
Original workspace: 11/11 CI gates ALL PASSING (Dec 29, 2026) with 36+ acceptance gates.

## Modules

### ring.rs (Meridian)
Exact BiquadRing R = Z[phi, sqrt(2)] with:
- 4-component BigInt representation (a + b*phi + c*sqrt(2) + d*phi*sqrt(2))
- 9-multiply nested Karatsuba (43.75% fewer DSP than naive 16-mul)
- Full Klein-4 Galois group (sigma_phi, sigma_s2, sigma)
- Exact zero-float sign comparison
- Positive-definite trace form
- Exact rational inverse via field norm
- R/47R packing (23-bit)
- Zero-dependency SHA-256
- FactoredR exponent guard (prevents bit-width blowup)

### split_crt4.rs (Meridian + standalone adaptation)
CRT 4-Lane Exact 4x4 Matrix Engine:
- 6 verified 30-bit totally-split primes p == +/-1, +/-9 (mod 40)
- Combined modulus > 10^54 (~180 bits)
- Ring isomorphism R/pR -> F_p^4 (4 independent scalar lanes)
- Matrix multiply via 4 scalar 4x4 multiplies per prime
- Matrix power ENTIRELY in fixed-width 64-bit lanes, CRT only at end
- Schoolbook reference for cross-verification

### zfractional4.rs (this session)
Exact fraction field K = Q(phi, sqrt(2)):
- ZFractional4 with Klein-4 Galois adjugate for exact division
- Cross-verified with ring.rs norm and inverse

## Tests

39 tests covering:
- Ring arithmetic (phi^2=phi+1, sqrt(2)^2=2, sqrt(5)^2=5)
- Karatsuba == Schoolbook cross-verification
- Galois group structure (Klein-4, homomorphism)
- Norm multiplicativity
- Exact sign comparison
- CRT lane roundtrip, multiplication homomorphism
- CRT 4x4 matrix multiply matches schoolbook (32/32 entries)
- CRT matrix power M^8 matches repeated schoolbook
- SHA-256 NIST test vectors

## OSCAR Verification

See `oscar/verify_shtuka_oscar.jl` for the independent OSCAR 1.9.0 verification:
- Hecke/FLINT: K=Q(phi,sqrt(2)), deg 4, Norm(phi^8)=+1, Tr=47
- Prime splitting: R/47R ~= F_{47^2} x F_{47^2} (NOT F_{47^4})
- GAP: H_3=120, PSL(2,7/13) collapse theorem, PSL(2,29) embedding
- polymake: exact Archimedean/Catalan polyhedral duality

## Build

```bash
cargo test --release
```
