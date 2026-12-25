#![cfg(feature = "strata-native-index")]

use rustilio_engine::strata_native_index::NativeScalarTextKvPlan;

#[test]
fn native_text_kv_plan_reports_page_rounding_and_local_saturation() {
    for (context, local, global) in [
        (1, 10_485_760, 2_097_152),
        (64, 10_485_760, 2_097_152),
        (65, 20_971_520, 4_194_304),
        (1024, 167_772_160, 33_554_432),
        (1025, 167_772_160, 35_651_584),
        (1_048_576, 167_772_160, 34_359_738_368),
    ] {
        let plan = NativeScalarTextKvPlan::for_context(context).unwrap();
        assert_eq!(plan.context(), context);
        assert_eq!(plan.reserved_local_bytes(), local);
        assert_eq!(plan.staged_global_ceiling_bytes(), global);
        assert_eq!(plan.required_cap_bytes(), local + global);
    }
}

#[test]
fn native_text_kv_plan_rejects_zero_and_out_of_envelope_context() {
    for n in [0, 1_048_577, u32::MAX] {
        assert!(NativeScalarTextKvPlan::for_context(n).is_err());
    }
}
