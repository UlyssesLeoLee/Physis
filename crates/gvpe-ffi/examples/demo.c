/*
 * gvpe-ffi C 端最小示例：场景生命周期 + 解析解校验 + 完整帧循环落地校验
 * =============================================================================
 * 演示的调用链（per crates/gvpe-ffi/src/lib.rs 的场景构建入口）：
 *
 *   create → set_gravity → add_body → body_set_velocity
 *          → step × M → body_get_transform / body_get_velocity
 *          → remove_body → destroy
 *
 * 以及 v0.13 新增的完整帧循环链路：
 *
 *   create → set_gravity → add_body(地面) → add_body(球)
 *          → body_set_inertia(可选) → step_world × M
 *          → body_get_transform / body_get_velocity
 *          → destroy
 *
 * 第一段校验目标：`gvpe_ffi_step` 走的是**半隐式（symplectic）Euler**
 *
 *   v_{n+1} = v_n + g * dt
 *   x_{n+1} = x_n + v_{n+1} * dt
 *
 * 故从静止（v_0 = 0）自由落体 n 步的闭式解是
 *
 *   v_n = n * g * dt
 *   x_n = g * dt^2 * n(n+1) / 2          （注意：不是 0.5*g*t^2）
 *
 * 本程序把实测位移与该闭式解逐分量比对，误差超阈值即 FAIL。
 *
 * 第二段校验目标：`gvpe_ffi_step_world` 走完整帧循环（宽相 → 窄相 →
 * 约束行 → 求解 → 写回）。半径 0.5 的球落到顶面在 y = 0 的静态地面上，
 * 静止高度应接近解析值 `0.5`（实测 0.49914837）。
 *
 * =============================================================================
 * 编译 / 运行（Windows + MSVC）
 * =============================================================================
 *
 * 0) 先构建静态库（gvpe-ffi 的 crate-type 含 staticlib）：
 *
 *    $env:PATH = "C:\Users\leo19\.rustup\toolchains\1.98.1-x86_64-pc-windows-msvc\bin;$env:PATH"
 *    $env:CARGO_TARGET_DIR = "D:\DevCache\physis-ffiscene"
 *    cd <仓库根>
 *    cargo build -p gvpe-ffi
 *    # 产物：D:\DevCache\physis-ffiscene\debug\gvpe_ffi.lib
 *
 * 1) 需要一个 MSVC x64 环境（Developer PowerShell for VS 2022，或先
 *    执行 vcvars64.bat）。然后在本文件所在目录执行：
 *
 *    cl /nologo /W4 /O2 demo.c /I ..\include ^
 *       /link ..\..\..\D:\DevCache\physis-ffiscene\debug\gvpe_ffi.lib ^
 *       ws2_32.lib advapi32.lib userenv.lib bcrypt.lib ntdll.lib msvcrt.lib
 *
 *    （Rust 静态库在 MSVC 上默认依赖的 native 库见 §"链接依赖"。）
 *
 * 2) 运行：
 *
 *    .\demo.exe
 *
 * =============================================================================
 * Linux / macOS（clang / gcc）
 * =============================================================================
 *
 *    cargo build -p gvpe-ffi                 # 产物 target/debug/libgvpe_ffi.a
 *    cc -O2 -I ../include demo.c \
 *       target/debug/libgvpe_ffi.a -lpthread -ldl -lm -o demo
 *    ./demo
 */

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h> /* memset：GvpeJointDesc 零初始化 */

#include "gvpe.h"

/* 与 gvpe.h 无关的场景常量。 */
#define DT       (1.0f / 60.0f)
#define STEPS    60
#define GRAVITY  (-9.81f)
#define Y0       100.0f
#define VX0      5.0f
#define RADIUS   0.5f
#define MASS     1.0f

/* 位移比较容差（米）：60 步、~5 m 量级的 f32 累积舍入上界约 1e-5 m。
 * 取 1e-3 m（相对 ~2e-4）留足余量，同时仍足以抓住"用了显式 Euler
 * 或忘了施加重力"这类数量级错误（那类偏差在 ~0.5 m 量级）。 */
#define TOL      1e-3f

/* 速度比较容差（米/秒）。 */
#define VEL_TOL  1e-4f

/* 帧循环场景常量：顶面在 y = 0 的静态地面（半边长 10）+ 从 y = 0.6 落下的球。
 * 解析静止高度 = 地面顶面 0 + 球半径 0.5。 */
#define GROUND_HALF   10.0f
#define BALL_Y0       0.6f
#define BALL_REST_Y   0.5f
#define WORLD_STEPS   400
/* 落地静置的求解档位（与 crates/gvpe-ffi/tests/step_world.rs 同一组）。 */
#define SUBSTEPS      4
#define ITERATIONS    12
/* 实测静止高度 0.49914837，与解析值差 8.5e-4；取 2e-3 留约 2.4 倍余量。 */
#define REST_TOL      2e-3f

static int fail(const char *what) {
    printf("FAIL: %s\n", what);
    return 1;
}

static int check_rc(int32_t rc, const char *what) {
    if (rc != 0) {
        printf("FAIL: %s 返回错误码 %d\n", what, (int)rc);
        return 1;
    }
    return 0;
}

/* 填一份球体 GvpeBodyDesc。 */
static void fill_sphere(GvpeBodyDesc *d, float y, float radius, float mass) {
    d->shape_kind = GVPE_SHAPE_SPHERE;
    d->shape_params[0] = radius;
    d->shape_params[1] = 0.0f;
    d->shape_params[2] = 0.0f;
    d->shape_params[3] = 0.0f;
    d->translation[0] = 0.0f;
    d->translation[1] = y;
    d->translation[2] = 0.0f;
    d->rotation[0] = 0.0f;
    d->rotation[1] = 0.0f;
    d->rotation[2] = 0.0f;
    d->rotation[3] = 1.0f;
    d->mass = mass;
    d->linear_damping = 0.0f;
}

/* 填一份立方体 GvpeBodyDesc（半边长 h）。 */
static void fill_box(GvpeBodyDesc *d, float x, float y, float z, float h, float mass) {
    d->shape_kind = GVPE_SHAPE_BOX3;
    d->shape_params[0] = h;
    d->shape_params[1] = h;
    d->shape_params[2] = h;
    d->shape_params[3] = 0.0f;
    d->translation[0] = x;
    d->translation[1] = y;
    d->translation[2] = z;
    d->rotation[0] = 0.0f;
    d->rotation[1] = 0.0f;
    d->rotation[2] = 0.0f;
    d->rotation[3] = 1.0f;
    d->mass = mass;
    d->linear_damping = 0.0f;
}

/* ------------------------------------------------------------------------- */
/* v0.13：完整帧循环落地校验                                                  */
/* ------------------------------------------------------------------------- */
static int demo_step_world(void) {
    int failures = 0;
    GvpeRuntime *rt;
    GvpeBodyDesc ground;
    GvpeBodyDesc ball;
    GvpeWorldStepParams p;
    GvpeWorldStepStats stats;
    GvpeTransform out;
    GvpeVelocity v_out;
    uint32_t ball_idx;
    int i;

    printf("\n=== 完整帧循环 gvpe_ffi_step_world ===\n");

    rt = gvpe_ffi_runtime_create();
    if (rt == NULL) {
        return fail("step_world: runtime_create 返回 NULL");
    }
    failures += check_rc(gvpe_ffi_set_gravity(rt, 0.0f, GRAVITY, 0.0f),
                         "step_world/set_gravity");

    /* 地面：中心取 -半边长,顶面才落在 y = 0（中心取错会让球"生在地里"）。 */
    fill_box(&ground, 0.0f, -GROUND_HALF, 0.0f, GROUND_HALF, 0.0f);
    failures += check_rc(gvpe_ffi_add_body(rt, &ground), "step_world/add_body(地面)");

    ball_idx = (uint32_t)gvpe_ffi_body_count(rt);
    fill_sphere(&ball, BALL_Y0, RADIUS, MASS);
    failures += check_rc(gvpe_ffi_add_body(rt, &ball), "step_world/add_body(球)");
    printf("场景             : 地面(index 0) + 球(index %u, y = %.2f, r = %.2f)\n",
           (unsigned)ball_idx, (double)BALL_Y0, (double)RADIUS);

    /* 惯量默认取逐形状精确值（球 = 2/5*m*r^2）,这里显式写一遍以说明
     * gvpe_ffi_body_set_inertia 的用法;非均质体 / 视觉形状 != 碰撞形状
     * 时才需要覆盖。 */
    {
        const float inertia[3] = {0.4f * MASS * RADIUS * RADIUS,
                                  0.4f * MASS * RADIUS * RADIUS,
                                  0.4f * MASS * RADIUS * RADIUS};
        failures += check_rc(
            gvpe_ffi_body_set_inertia(rt, ball_idx, inertia),
            "step_world/body_set_inertia");
        printf("body_set_inertia : ok (I = %.6f kg*m^2, 各向同性)\n",
               (double)inertia[0]);
    }

    /* 参数越界必须被拒 —— 这是"挡住会拖死宿主线程的输入"的接口侧护栏。 */
    {
        GvpeWorldStepParams bad;
        int32_t rc;
        bad.dt = DT;
        bad.substeps = 0;
        bad.iterations = ITERATIONS;
        rc = gvpe_ffi_step_world(rt, &bad, NULL);
        if (rc != GVPE_ERR_INVALID_ARGUMENT) {
            failures += fail("step_world/substeps=0 应返 GVPE_ERR_INVALID_ARGUMENT(8)");
        } else {
            printf("substeps=0 拒绝  : ok (返 8,未推进状态)\n");
        }
        bad.substeps = GVPE_MAX_WORLD_SUBSTEPS + 1;
        rc = gvpe_ffi_step_world(rt, &bad, NULL);
        if (rc != GVPE_ERR_INVALID_ARGUMENT) {
            failures += fail("step_world/substeps 超上限应返 8");
        } else {
            printf("substeps 超上限  : ok (返 8,上限 = %d)\n",
                   (int)GVPE_MAX_WORLD_SUBSTEPS);
        }
    }

    p.dt = DT;
    p.substeps = SUBSTEPS;
    p.iterations = ITERATIONS;
    for (i = 0; i < WORLD_STEPS; ++i) {
        failures += check_rc(gvpe_ffi_step_world(rt, &p, &stats), "step_world");
    }
    printf("step_world x %-3d  : ok (dt = 1/60 s, substeps = %d, iterations = %d)\n",
           WORLD_STEPS, SUBSTEPS, ITERATIONS);
    printf("统计             : manifolds = %u, rows = %u, islands = %u, "
           "largest = %u, warm-start 命中 = %u\n",
           (unsigned)stats.contact_manifolds, (unsigned)stats.constraint_rows,
           (unsigned)stats.island_count, (unsigned)stats.largest_island,
           (unsigned)stats.warm_start_hits);
    if (stats.guard_rollbacks != 0 || stats.speed_clamps != 0) {
        failures += fail("正常输入不应触发护栏（guard_rollbacks / speed_clamps）");
    }

    failures += check_rc(gvpe_ffi_body_get_transform(rt, ball_idx, &out),
                         "step_world/body_get_transform");
    failures += check_rc(gvpe_ffi_body_get_velocity(rt, ball_idx, &v_out),
                         "step_world/body_get_velocity");

    printf("\n--- 落地静置高度 ---\n");
    printf("  y: measured %12.7f   analytic %12.7f   diff %+.3e\n",
           (double)out.translation[1], (double)BALL_REST_Y,
           (double)(out.translation[1] - BALL_REST_Y));
    if (fabsf(out.translation[1] - BALL_REST_Y) > REST_TOL) {
        failures += fail("球未静止在解析高度附近（接触求解没生效?）");
    }
    if (fabsf(out.translation[0]) > TOL || fabsf(out.translation[2]) > TOL) {
        failures += fail("无水平外力,x / z 不应漂移");
    }
    /* 入睡后速度必须精确为 0（残留速度会让调用方按外推继续运动）。 */
    if (v_out.linear[0] != 0.0f || v_out.linear[1] != 0.0f ||
        v_out.linear[2] != 0.0f || v_out.angular[0] != 0.0f ||
        v_out.angular[1] != 0.0f || v_out.angular[2] != 0.0f) {
        failures += fail("静置物体入睡后速度应精确为 0");
    } else {
        printf("  入睡后速度      : 精确 0（6 个分量）\n");
    }

    gvpe_ffi_runtime_destroy(rt);
    if (failures == 0) {
        printf("step_world 段    : PASS\n");
    }
    return failures;
}

/* 关节段（v0.14）：摆锤 = 静态锚点 + 距离关节 + 摆球。
 *
 * 覆盖三个新入口，并演示两个 C 端必须知道的行为：
 *   1. 关节 id 不复用 —— 删掉后再用旧 id 返 8，不会误删到别的关节；
 *   2. remove_body 是保序压缩 —— 库内会同步重映射关节的 body 索引，
 *      所以删掉一个**无关**的 body 不会让关节失效。
 */
static int demo_joint(void) {
    int failures = 0;
    GvpeRuntime *rt;
    GvpeBodyDesc desc;
    GvpeJointDesc jd;
    GvpeWorldStepParams p;
    GvpeWorldStepStats stats;
    GvpeTransform anchor_out, bob_out;
    uint32_t anchor_idx, bob_idx, spare_idx, n_joints = 0;
    float dx, dy, dist;
    int i;

    rt = gvpe_ffi_runtime_create();
    if (rt == NULL) {
        return fail("gvpe_ffi_runtime_create 返回 NULL");
    }
    (void)gvpe_ffi_set_gravity(rt, 0.0f, GRAVITY, 0.0f);

    /* 静态锚点（mass = 0）挂在世界原点。 */
    anchor_idx = (uint32_t)gvpe_ffi_body_count(rt);
    fill_sphere(&desc, 0.0f, RADIUS, 0.0f);
    failures += check_rc(gvpe_ffi_add_body(rt, &desc), "add_body(anchor)");

    /* 摆球从水平位置 (1, 0, 0) 起步。 */
    bob_idx = (uint32_t)gvpe_ffi_body_count(rt);
    fill_sphere(&desc, 0.0f, RADIUS, 1.0f);
    desc.translation[0] = 1.0f;
    failures += check_rc(gvpe_ffi_add_body(rt, &desc), "add_body(bob)");

    /* 距离关节：两锚点都在体心，静止长度 1.0。 */
    memset(&jd, 0, sizeof(jd));
    jd.kind = GVPE_JOINT_DISTANCE;
    jd.body_a = anchor_idx;
    jd.body_b = bob_idx;
    jd.rest_length = 1.0f;
    jd.compliance = 0.0f;
    failures += check_rc(gvpe_ffi_add_joint(rt, &jd), "add_joint");
    failures += check_rc(gvpe_ffi_joint_count(rt, &n_joints), "joint_count");
    if (n_joints != 1) {
        failures += fail("joint_count 应为 1");
    } else {
        printf("  add_joint        : ok (joint_count = %u)\n", (unsigned)n_joints);
    }

    /* 校验：自环应被拒（8 = GVPE_ERR_INVALID_ARGUMENT）。 */
    jd.body_b = anchor_idx;
    if (gvpe_ffi_add_joint(rt, &jd) != GVPE_ERR_INVALID_ARGUMENT) {
        failures += fail("自环关节应被拒绝(8)");
    } else {
        printf("  自环拒绝         : ok (返 8)\n");
    }
    jd.body_b = bob_idx;

    /* 摆 200 帧，验证距离被钉在静止长度上。 */
    p.dt = 1.0f / 60.0f;
    p.substeps = SUBSTEPS;
    p.iterations = ITERATIONS;
    for (i = 0; i < 200; ++i) {
        if (gvpe_ffi_step_world(rt, &p, &stats) != 0) {
            failures += fail("step_world 在关节场景下失败");
            break;
        }
    }
    (void)gvpe_ffi_body_get_transform(rt, anchor_idx, &anchor_out);
    (void)gvpe_ffi_body_get_transform(rt, bob_idx, &bob_out);
    dx = bob_out.translation[0] - anchor_out.translation[0];
    dy = bob_out.translation[1] - anchor_out.translation[1];
    dist = sqrtf(dx * dx + dy * dy);
    /* 实测 1.000472（见 tests/joint.rs 的容差来源）。 */
    if (fabsf(dist - 1.0f) > 2e-3f) {
        failures += fail("距离关节应把间距钉在 1.0");
    } else {
        printf("  间距             : %.6f（静止长度 1.0）\n", (double)dist);
    }
    if (bob_out.translation[1] >= -0.1f) {
        failures += fail("摆球应荡到锚点下方");
    } else {
        printf("  摆球 y           : %.4f（已荡到锚点下方）\n",
               (double)bob_out.translation[1]);
    }

    /* remove_body 是保序压缩：删掉一个**无关**的 body（插在锚点与摆球之间）
     * 后，关节的 body 索引会被库内重映射，约束必须仍然生效。 */
    spare_idx = (uint32_t)gvpe_ffi_body_count(rt);
    fill_sphere(&desc, 5.0f, RADIUS, 1.0f);
    failures += check_rc(gvpe_ffi_add_body(rt, &desc), "add_body(spare)");
    failures += check_rc(gvpe_ffi_remove_body(rt, spare_idx), "remove_body(spare)");
    failures += check_rc(gvpe_ffi_joint_count(rt, &n_joints), "joint_count(after remove)");
    if (n_joints != 1) {
        failures += fail("删掉无关 body 后关节数应仍为 1");
    } else {
        printf("  索引重映射       : ok (删无关 body 后 joint_count = 1)\n");
    }

    /* 关节 id 不复用。 */
    failures += check_rc(gvpe_ffi_remove_joint(rt, 0), "remove_joint");
    if (gvpe_ffi_remove_joint(rt, 0) != GVPE_ERR_INVALID_ARGUMENT) {
        failures += fail("重复移除同一 id 应返 8");
    } else {
        printf("  id 不复用        : ok (旧 id 0 再删返 8)\n");
    }

    gvpe_ffi_runtime_destroy(rt);
    if (failures == 0) {
        printf("joint 段          : PASS\n");
    }
    return failures;
}

int main(void) {
    int failures = 0;
    GvpeRuntime *rt;
    GvpeBodyDesc desc;
    GvpeVelocity v0;
    GvpeVelocity v_out;
    GvpeTransform x_out;
    GvpeTransform tmp;
    uint32_t idx;
    float expect_y, expect_x, expect_vy;
    float drop_analytic;
    int i;

    /* ---------------------------------------------------------------- */
    /* 1. create                                                        */
    /* ---------------------------------------------------------------- */
    rt = gvpe_ffi_runtime_create();
    if (rt == NULL) {
        return fail("gvpe_ffi_runtime_create 返回 NULL");
    }
    printf("create              : ok (handle 非空)\n");
    printf("body_count (空场景) : %d\n", (int)gvpe_ffi_body_count(rt));

    /* ---------------------------------------------------------------- */
    /* 2. set_gravity（默认即 (0,-9.81,0)，这里显式设定以证明入口可用）    */
    /* ---------------------------------------------------------------- */
    failures += check_rc(gvpe_ffi_set_gravity(rt, 0.0f, GRAVITY, 0.0f), "set_gravity");
    printf("set_gravity         : ok (0, %.2f, 0)\n", (double)GRAVITY);

    /* ---------------------------------------------------------------- */
    /* 3. add_body：新 body 的索引 = 调用前的 body_count()               */
    /* ---------------------------------------------------------------- */
    idx = (uint32_t)gvpe_ffi_body_count(rt);
    desc.shape_kind = GVPE_SHAPE_SPHERE;
    desc.shape_params[0] = RADIUS; /* sphere: [r, -, -, -] */
    desc.shape_params[1] = 0.0f;
    desc.shape_params[2] = 0.0f;
    desc.shape_params[3] = 0.0f;
    desc.translation[0] = 0.0f;
    desc.translation[1] = Y0;
    desc.translation[2] = 0.0f;
    desc.rotation[0] = 0.0f; /* 单位四元数 xyzw */
    desc.rotation[1] = 0.0f;
    desc.rotation[2] = 0.0f;
    desc.rotation[3] = 1.0f;
    desc.mass = MASS;           /* > 0 → dynamic body */
    desc.linear_damping = 0.0f; /* 无阻尼 */
    failures += check_rc(gvpe_ffi_add_body(rt, &desc), "add_body");
    printf("add_body            : ok (index = %u, body_count = %d)\n",
           (unsigned)idx, (int)gvpe_ffi_body_count(rt));

    /* ---------------------------------------------------------------- */
    /* 4. body_set_velocity：注入初速度（GvpeBodyDesc 不含初速度字段）      */
    /* ---------------------------------------------------------------- */
    v0.linear[0] = VX0;
    v0.linear[1] = 0.0f;
    v0.linear[2] = 0.0f;
    v0.angular[0] = 0.0f;
    v0.angular[1] = 0.0f;
    v0.angular[2] = 0.0f;
    failures += check_rc(gvpe_ffi_body_set_velocity(rt, idx, &v0), "body_set_velocity");
    printf("body_set_velocity   : ok (v0 = (%.2f, 0, 0))\n", (double)VX0);

    /* ---------------------------------------------------------------- */
    /* 5. step × STEPS                                                 */
    /* ---------------------------------------------------------------- */
    for (i = 0; i < STEPS; ++i) {
        failures += check_rc(gvpe_ffi_step(rt, DT), "step");
    }
    printf("step x %-3d          : ok (dt = 1/60 s, T = %.2f s)\n", STEPS, (double)DT * STEPS);

    /* ---------------------------------------------------------------- */
    /* 6. 读回 transform / velocity 并与解析解比对                         */
    /* ---------------------------------------------------------------- */
    failures += check_rc(gvpe_ffi_body_get_transform(rt, idx, &x_out), "body_get_transform");
    failures += check_rc(gvpe_ffi_body_get_velocity(rt, idx, &v_out), "body_get_velocity");

    /* 半隐式 Euler 闭式解：v_n = n*g*dt;x_n = g*dt^2*n(n+1)/2。 */
    drop_analytic = GRAVITY * DT * DT * ((float)STEPS * ((float)STEPS + 1.0f) * 0.5f);
    expect_y = Y0 + drop_analytic;
    /* 水平方向不受重力影响：半隐式下 v_x 恒定 → x = x0 + v_x * T。 */
    expect_x = VX0 * DT * (float)STEPS;
    expect_vy = GRAVITY * (float)STEPS * DT;

    printf("\n--- 实测 vs 解析解（半隐式 Euler）---\n");
    printf("  x: measured %12.7f   analytic %12.7f   diff %+.3e\n",
           (double)x_out.translation[0], (double)expect_x,
           (double)(x_out.translation[0] - expect_x));
    printf("  y: measured %12.7f   analytic %12.7f   diff %+.3e\n",
           (double)x_out.translation[1], (double)expect_y,
           (double)(x_out.translation[1] - expect_y));
    printf("  v: measured %12.7f   analytic %12.7f   diff %+.3e\n",
           (double)v_out.linear[1], (double)expect_vy,
           (double)(v_out.linear[1] - expect_vy));
    printf("  位移（下落量）: measured %.7f   analytic %.7f\n",
           (double)(x_out.translation[1] - Y0), (double)drop_analytic);

    if (fabsf(x_out.translation[0] - expect_x) > TOL) {
        failures += fail("x 位移与解析解偏差过大");
    }
    if (fabsf(x_out.translation[1] - expect_y) > TOL) {
        failures += fail("y 位移与解析解偏差过大（半隐式 Euler 闭式解不匹配）");
    }
    if (fabsf(v_out.linear[1] - expect_vy) > VEL_TOL) {
        failures += fail("累积速度与解析解偏差过大");
    }
    /* z 分量既无初速度也无重力 → 必须保持在 0。 */
    if (fabsf(x_out.translation[2]) > TOL) {
        failures += fail("z 分量不应变化");
    }

    /* ---------------------------------------------------------------- */
    /* 7. remove_body：保序压缩，压缩后最高索引立即失效                     */
    /* ---------------------------------------------------------------- */
    failures += check_rc(gvpe_ffi_remove_body(rt, idx), "remove_body");
    printf("\nremove_body         : ok (body_count = %d)\n", (int)gvpe_ffi_body_count(rt));
    /* idx 现在越过上界 → 错误码 GVPE_ERR_BODY_OUT_OF_BOUNDS(4)。 */
    if (gvpe_ffi_body_get_transform(rt, idx, &tmp) != GVPE_ERR_BODY_OUT_OF_BOUNDS) {
        failures += fail("remove 后旧索引应返 GVPE_ERR_BODY_OUT_OF_BOUNDS(4)");
    } else {
        printf("remove_body 索引失效 : ok (旧索引 %u 返 4)\n", (unsigned)idx);
    }

    /* ---------------------------------------------------------------- */
    /* 8. destroy                                                       */
    /* ---------------------------------------------------------------- */
    gvpe_ffi_runtime_destroy(rt);
    rt = NULL;
    printf("destroy             : ok\n");

    /* ---------------------------------------------------------------- */
    /* 9. 完整帧循环段（v0.13）                                          */
    /* ---------------------------------------------------------------- */
    failures += demo_step_world();

    /* ---------------------------------------------------------------- */
    /* 10. 关节段（v0.14）                                              */
    /* ---------------------------------------------------------------- */
    failures += demo_joint();

    if (failures == 0) {
        printf("\nPASS: 生命周期全部入口可用，重力位移符合半隐式 Euler 解析解，"
               "帧循环落地高度符合解析值，关节约束生效。\n");
        return 0;
    }
    printf("\nFAIL: %d 项检查未通过。\n", failures);
    return 1;
}
