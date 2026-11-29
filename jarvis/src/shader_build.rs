//! Checks the WGSL shaders with naga and writes the ones whose source changed.

use fenrir_utils::file_helpers::try_save_bytes_to_file;
use wgpu::naga;

use crate::file_handling::{load_bytes_of_file, read_modified_time_of_file_in_nanoseconds};
use crate::{IONode, RebuildDecisionKind};

/// The ending of the name of a compute shader.
pub(crate) const COMPUTE_SHADER_SUFFIX: &str = "_compute.wgsl";
/// How many textures and samplers a fragment shader takes.
pub(crate) const FRAGMENT_SAMPLER_COUNT: usize = 1;
/// The ending of the name of a fragment shader.
pub(crate) const FRAGMENT_SHADER_SUFFIX: &str = "_fragment.wgsl";
/// The extension of the source of a shader.
pub(crate) const SHADER_SOURCE_EXTENSION: &str = ".wgsl";
/// The binding of the uniform block of a vertex shader, the `register(b0)` of the Odin version.
pub(crate) const UNIFORM_BLOCK_REGISTER: naga::ResourceBinding = naga::ResourceBinding {
    group: 0,
    binding: 0,
};
/// The ending of the name of a vertex shader.
pub(crate) const VERTEX_SHADER_SUFFIX: &str = "_vertex.wgsl";

/// Checks a shader and writes it to the output directory when its output is older than its
/// source.
///
/// Returns whether the shader was written, or `None` when it could not be checked or written.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the interface is checked as the Odin procedure checks it"
)]
pub(crate) fn build_shader_when_it_is_out_of_date(
    shader_name: &str,
    source_directory: &str,
    output_directory: &str,
    the_interface_of_jarvis_is_checked: bool,
    shader_source_extension: &str,
    shader_binary_extension: &str,
    vertex_shader_suffix: &str,
    fragment_shader_suffix: &str,
    compute_shader_suffix: &str,
    fragment_sampler_count: usize,
    uniform_block_register: naga::ResourceBinding,
) -> Option<bool> {
    let result_of_read_stage_from_name_of_shader = read_stage_from_name_of_shader(
        shader_name,
        vertex_shader_suffix,
        fragment_shader_suffix,
        compute_shader_suffix,
    );

    let Some(stage_from_the_name_of_the_shader) = result_of_read_stage_from_name_of_shader else {
        tracing::warn!("jarvis | {shader_name} | the name says no stage");
        return None;
    };

    let output_path = format!(
        "{output_directory}/{}{shader_binary_extension}",
        shader_name
            .strip_suffix(shader_source_extension)
            .unwrap_or(shader_name)
    );
    let modified_time_of_the_file_in_nanoseconds_output_ns =
        read_modified_time_of_file_in_nanoseconds(&output_path).unwrap_or(0);
    let source_path = format!("{source_directory}/{shader_name}");
    let modified_time_of_the_file_in_nanoseconds_source_ns =
        read_modified_time_of_file_in_nanoseconds(&source_path).unwrap_or(0);
    if !is_output_older_than_source(
        modified_time_of_the_file_in_nanoseconds_source_ns,
        modified_time_of_the_file_in_nanoseconds_output_ns,
    ) {
        return Some(false);
    }

    let text = load_bytes_of_file(&source_path)?;

    let mut clean = false;
    if the_interface_of_jarvis_is_checked {
        clean = is_interface_of_shader_valid(
            &String::from_utf8_lossy(&text),
            shader_name,
            fragment_shader_suffix,
            fragment_sampler_count,
            uniform_block_register,
        );
    }

    if the_interface_of_jarvis_is_checked && !clean {
        return None;
    }

    tracing::debug!(
        "jarvis | shader compile started | {source_path} as {stage_from_the_name_of_the_shader:?}"
    );

    let result_of_try_compile_shader = try_compile_shader(
        stage_from_the_name_of_the_shader,
        &source_path,
        &output_path,
    );

    if !result_of_try_compile_shader {
        return None;
    }

    Some(true)
}

/// Decides whether an output is rebuilt from the stamps of its newest source, of itself and of
/// the sources of its last failed rebuild.
#[must_use]
pub(crate) fn determine_rebuild_based_on_stamps(
    newest_source_ns: i64,
    output_ns: i64,
    failed_source_ns: Option<i64>,
) -> RebuildDecisionKind {
    if !is_output_older_than_source(newest_source_ns, output_ns) {
        return RebuildDecisionKind::UpToDate;
    }

    if failed_source_ns == Some(newest_source_ns) {
        return RebuildDecisionKind::SkipFailed;
    }

    RebuildDecisionKind::Rebuild
}

/// Returns whether the interface of a shader is the one jarvis draws with: a fragment shader
/// takes one texture array and one sampler, and a vertex shader starts its uniform block with
/// `mvp` and `time` and reads the quad corner and the sprite instance in their order.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the checks stay in one procedure, as in the Odin code"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the uniform block is checked as the Odin procedure checks it"
)]
pub(crate) fn is_interface_of_shader_valid(
    shader_text: &str,
    shader_name: &str,
    fragment_shader_suffix: &str,
    fragment_sampler_count: usize,
    uniform_block_register: naga::ResourceBinding,
) -> bool {
    if shader_text.is_empty() {
        tracing::error!(
            "jarvis | the shader {shader_name} has empty text, so its interface is not valid"
        );
        return false;
    }

    let module = match naga::front::wgsl::parse_str(shader_text) {
        Ok(module) => module,
        Err(parse_error) => {
            tracing::error!(
                "jarvis | {shader_name} | the interface could not be read: {}",
                parse_error.emit_to_string(shader_text)
            );
            return false;
        }
    };

    let mut clean = true;

    if shader_name.ends_with(fragment_shader_suffix) {
        let mut texture_count = 0;
        let mut sampler_count = 0;
        for (_, global_variable) in module.global_variables.iter() {
            match module.types.get_handle(global_variable.ty) {
                Ok(naga::Type {
                    inner:
                        naga::TypeInner::Image {
                            dim: naga::ImageDimension::D2,
                            arrayed: true,
                            ..
                        },
                    ..
                }) => texture_count += 1,
                Ok(naga::Type {
                    inner: naga::TypeInner::Sampler { .. },
                    ..
                }) => sampler_count += 1,
                Ok(_) | Err(_) => {}
            }
        }

        if texture_count != fragment_sampler_count || sampler_count != fragment_sampler_count {
            tracing::error!(
                "jarvis | {shader_name} | a fragment shader takes one texture and one sampler"
            );
            clean = false;
        }

        return clean;
    }

    let uniform_block_is_present = module.global_variables.iter().any(|(_, global_variable)| {
        global_variable.space == naga::AddressSpace::Uniform
            && global_variable.binding.as_ref() == Some(&uniform_block_register)
    });
    let mut the_uniform_block_in_the_order_of_the_interface = false;
    if uniform_block_is_present {
        the_uniform_block_in_the_order_of_the_interface =
            is_uniform_block_in_order_of_interface(&module, uniform_block_register);
    }

    if uniform_block_is_present && !the_uniform_block_in_the_order_of_the_interface {
        tracing::error!(
            "jarvis | {shader_name} | the uniform block at @group({}) @binding({}) does not start with mvp, or its second field is not time",
            uniform_block_register.group,
            uniform_block_register.binding
        );
        clean = false;
    }

    let mut inputs_of_the_vertex_shader = Vec::new();
    let vertex_entry_points = module
        .entry_points
        .iter()
        .filter(|entry_point| entry_point.stage == naga::ShaderStage::Vertex);
    for entry_point in vertex_entry_points {
        for argument in &entry_point.function.arguments {
            if let Some(naga::Binding::Location { location, .. }) = argument.binding {
                inputs_of_the_vertex_shader
                    .push((location, argument.name.clone().unwrap_or_default()));
                continue;
            }

            let Ok(naga::Type {
                inner: naga::TypeInner::Struct { members, .. },
                ..
            }) = module.types.get_handle(argument.ty)
            else {
                continue;
            };

            for member in members {
                if let Some(naga::Binding::Location { location, .. }) = member.binding {
                    inputs_of_the_vertex_shader
                        .push((location, member.name.clone().unwrap_or_default()));
                }
            }
        }
    }

    const SPRITE_INSTANCE_FIELD_NAMES: [&str; 7] = [
        "pos",
        "size",
        "uv_rect",
        "color",
        "rotation",
        "atlas_index",
        "padding",
    ];
    let struct_field_names = SPRITE_INSTANCE_FIELD_NAMES;
    let mut found_at = 0;
    for index in 0..=struct_field_names.len() {
        let input = if index == 0 {
            const SHADER_UNIT_POSITION_INPUT: &str = "unit_pos";
            SHADER_UNIT_POSITION_INPUT
        } else {
            struct_field_names
                .get(index - 1)
                .copied()
                .unwrap_or_default()
        };
        let Some((index_at, (_, name_of_the_input))) = inputs_of_the_vertex_shader
            .iter()
            .enumerate()
            .find(|(_, (location, _))| usize::try_from(*location) == Ok(index))
        else {
            continue;
        };

        if name_of_the_input != input {
            tracing::error!("jarvis | {shader_name} | location {index} must carry {input}");
            clean = false;
            continue;
        }

        if index_at < found_at {
            tracing::error!("jarvis | {shader_name} | {input} stands out of order");
            clean = false;
        }

        found_at = index_at;
    }

    clean
}

/// Returns whether a directory entry is the source of a shader.
#[must_use]
pub(crate) fn is_io_node_a_shader_source(io_node: &IONode, shader_source_extension: &str) -> bool {
    !io_node.is_directory && io_node.name.ends_with(shader_source_extension)
}

/// Returns whether an output is older than its source, which a missing output always is.
#[must_use]
pub(crate) const fn is_output_older_than_source(source_ns: i64, output_ns: i64) -> bool {
    output_ns <= 0 || output_ns < source_ns
}

/// Returns whether the uniform block at the register starts with `mvp`, a 4 by 4 matrix, and
/// when it has a second member, whether that is `time`, a float.
#[must_use]
pub(crate) fn is_uniform_block_in_order_of_interface(
    module: &naga::Module,
    uniform_block_register: naga::ResourceBinding,
) -> bool {
    let Some((_, uniform_block)) = module.global_variables.iter().find(|(_, global_variable)| {
        global_variable.space == naga::AddressSpace::Uniform
            && global_variable.binding.as_ref() == Some(&uniform_block_register)
    }) else {
        return false;
    };

    let Ok(naga::Type {
        inner: naga::TypeInner::Struct { members, .. },
        ..
    }) = module.types.get_handle(uniform_block.ty)
    else {
        return false;
    };

    let Some(first) = members.first() else {
        return false;
    };

    let first_is_mvp = first.name.as_deref() == Some("mvp")
        && module.types.get_handle(first.ty).is_ok_and(|ty| {
            ty.inner
                == naga::TypeInner::Matrix {
                    columns: naga::VectorSize::Quad,
                    rows: naga::VectorSize::Quad,
                    scalar: naga::Scalar::F32,
                }
        });
    if !first_is_mvp {
        return false;
    }

    let Some(second) = members.get(1) else {
        return true;
    };

    second.name.as_deref() == Some("time")
        && module
            .types
            .get_handle(second.ty)
            .is_ok_and(|ty| ty.inner == naga::TypeInner::Scalar(naga::Scalar::F32))
}

/// Returns the stage the name of a shader says, or `None` when its name says no stage.
#[must_use]
pub(crate) fn read_stage_from_name_of_shader(
    shader_name: &str,
    vertex_shader_suffix: &str,
    fragment_shader_suffix: &str,
    compute_shader_suffix: &str,
) -> Option<naga::ShaderStage> {
    if shader_name.ends_with(vertex_shader_suffix) {
        return Some(naga::ShaderStage::Vertex);
    }

    if shader_name.ends_with(fragment_shader_suffix) {
        return Some(naga::ShaderStage::Fragment);
    }

    if shader_name.ends_with(compute_shader_suffix) {
        return Some(naga::ShaderStage::Compute);
    }

    None
}

/// Parses and validates the WGSL source of a shader with naga, checks that it holds an entry
/// point of its stage and writes the validated text to the output.
///
/// Returns whether the output is written.
#[must_use]
pub(crate) fn try_compile_shader(
    stage: naga::ShaderStage,
    source_path: &str,
    output_path: &str,
) -> bool {
    let Some(bytes_of_the_source) = load_bytes_of_file(source_path) else {
        return false;
    };
    let Ok(text) = String::from_utf8(bytes_of_the_source) else {
        tracing::warn!("jarvis | the shader compiler refused {source_path}: it is not UTF-8 text");
        return false;
    };

    let module = match naga::front::wgsl::parse_str(&text) {
        Ok(module) => module,
        Err(parse_error) => {
            tracing::warn!(
                "jarvis | the shader compiler refused {source_path}: {}",
                parse_error.emit_to_string(&text)
            );
            return false;
        }
    };

    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::default(),
    );
    if let Err(validation_error) = validator.validate(&module) {
        tracing::warn!(
            "jarvis | the shader compiler refused {source_path}: {}",
            validation_error.emit_to_string(&text)
        );
        return false;
    }

    if !module
        .entry_points
        .iter()
        .any(|entry_point| entry_point.stage == stage)
    {
        tracing::warn!(
            "jarvis | the shader compiler refused {source_path}: it holds no {stage:?} entry point"
        );
        return false;
    }

    if !try_save_bytes_to_file(output_path, text.as_bytes()) {
        return false;
    }

    tracing::debug!("jarvis | shader compiled | {source_path} to {output_path}");

    true
}

#[cfg(test)]
#[path = "shader_build_tests.rs"]
mod tests;
