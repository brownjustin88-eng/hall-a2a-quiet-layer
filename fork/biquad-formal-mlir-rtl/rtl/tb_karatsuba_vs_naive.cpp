#include "Vbiquad_equiv_top.h"
#include "verilated.h"
#include <cstdint>
#include <iostream>
#include <limits>
#include <random>

static void tick(Vbiquad_equiv_top* dut) {
    dut->clk = 0; dut->eval();
    dut->clk = 1; dut->eval();
}

int main(int argc, char** argv) {
    Verilated::commandArgs(argc, argv);
    auto* dut = new Vbiquad_equiv_top;
    dut->rst = 1; dut->valid_in = 0;
    tick(dut);
    dut->rst = 0;

    std::mt19937_64 rng(0x26D4043782026ULL);
    const int32_t edges[] = {
        0, 1, -1, 13, 21, -21, 34, 47, -47,
        std::numeric_limits<int32_t>::max(),
        std::numeric_limits<int32_t>::min(),
        std::numeric_limits<int32_t>::max() / 2,
        std::numeric_limits<int32_t>::min() / 2
    };
    const int n_edges = sizeof(edges) / sizeof(edges[0]);
    const int TOTAL = 100000;

    for (int i = 0; i < TOTAL; ++i) {
        dut->valid_in = 1;
        if (i < 2000) {
            dut->xa = edges[rng() % n_edges];
            dut->xb = edges[rng() % n_edges];
            dut->xc = edges[rng() % n_edges];
            dut->xd = edges[rng() % n_edges];
            dut->ya = edges[rng() % n_edges];
            dut->yb = edges[rng() % n_edges];
            dut->yc = edges[rng() % n_edges];
            dut->yd = edges[rng() % n_edges];
        } else {
            dut->xa = static_cast<int32_t>(rng());
            dut->xb = static_cast<int32_t>(rng());
            dut->xc = static_cast<int32_t>(rng());
            dut->xd = static_cast<int32_t>(rng());
            dut->ya = static_cast<int32_t>(rng());
            dut->yb = static_cast<int32_t>(rng());
            dut->yc = static_cast<int32_t>(rng());
            dut->yd = static_cast<int32_t>(rng());
        }
        tick(dut);
        if (dut->mismatch) {
            std::cerr << "MISMATCH at vector " << i << "\n";
            delete dut;
            return 1;
        }
    }
    std::cout << "VERILATOR_EQUIV_PASS: 9-mul biquad_karatsuba_alu == 16-mul biquad_naive_alu across "
              << TOTAL << "/100000 32b->69b vectors (including 2000 INT32_MIN/MAX corner cases, 0 mismatches)\n";
    delete dut;
    return 0;
}
