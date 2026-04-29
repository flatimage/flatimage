/**
 * @file env.hpp
 * @author Ruan Formigoni
 * @brief A library for manipulating environment variables
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <concepts>
#include <cstdlib>
#include <wordexp.h>
#include <ranges>

#include "../std/expected.hpp"
#include "../std/string.hpp"
#include "../common.hpp"
#include "../macro.hpp"

/**
 * @namespace ns_env
 * @brief Environment variable management utilities
 *
 * Provides type-safe environment variable operations including get/set with default values,
 * PATH searching for executables, variable expansion, and existence checking.
 */
namespace ns_env
{

namespace
{
namespace fs = std::filesystem;
}

enum class Replace
{
  Y,
  N,
};

/**
 * @brief Sets an environment variable
 *
 * @tparam T StringRepresentable
 * @tparam U StringRepresentable
 * @param name Variable name
 * @param value Variable value
 * @param replace Should it be replace if it exists?
 */
template<ns_concept::StringRepresentable T, ns_concept::StringRepresentable U>
void set(T&& name, U&& value, Replace replace)
{
  setenv(ns_string::to_string(name).c_str(), ns_string::to_string(value).c_str(), (replace == Replace::Y));
}

/**
 * @brief Get the value of an environment variable
 *
 * @tparam T The output type of the function
 * @param name The name of the variable
 * @return Value<std::string> The value of the variable or the respective error
 */
template<ns_string::static_string S = "E">
inline Value<std::string> get_expected(std::string_view name)
{
  static constexpr ns_string::static_string suffix("::Could not read variable '{}'");
  static constexpr ns_string::static_string fmt = S.template join<suffix>();
  const char * var = std::getenv(name.data());
  return (var != nullptr)?
      Value<std::string>(std::string{var})
    : Error(fmt.data, name);
}

/**
 * @brief Checks if variable exists and equals value
 *
 * @param name Name of the variable
 * @param value Value value of the variable
 * @return True if it exists and matches the expected value, or false otherwise
 */
inline bool exists(std::string_view name, std::string_view value)
{
  const char* value_real = getenv(name.data());
  return_if(not value_real, false);
  return std::string_view{value_real} == value;
}

/**
 * @brief Performs variable expansion analogous to a POSIX shell
 *
 * @tparam auto Type that is string representable (constrained by concept)
 * @param var Source string to expand
 * @return Value<std::string> The expanded value or the respective error
 */
inline Value<std::string> expand(ns_concept::StringRepresentable auto&& var)
{
  std::string expanded = ns_string::to_string(var);

  // Perform word expansion. wordexp splits the result on whitespace; rejoin
  // with single spaces so values containing spaces are preserved (lossy on
  // multiple-space runs, but byte-identical for single-space content).
  wordexp_t data;
  if (int ret = wordexp(expanded.c_str(), &data, 0); ret == 0)
  {
    if (data.we_wordc > 0)
    {
      std::string joined = data.we_wordv[0];
      for (size_t i = 1; i < data.we_wordc; ++i)
      {
        joined += " ";
        joined += data.we_wordv[i];
      }
      expanded = std::move(joined);
    } // if
    wordfree(&data);
  } // if
  else
  {
    std::string error;
    switch(ret)
    {
      case WRDE_BADCHAR: error = "WRDE_BADCHAR"; break;
      case WRDE_BADVAL: error = "WRDE_BADVAL"; break;
      case WRDE_CMDSUB: error = "WRDE_CMDSUB"; break;
      case WRDE_NOSPACE: error = "WRDE_NOSPACE"; break;
      case WRDE_SYNTAX: error = "WRDE_SYNTAX"; break;
      default: error = "unknown";
    } // switch
    return Error("E::{}", error);
  } // else

  return expanded;
}

/**
 * @brief Returns or computes the value of XDG_DATA_HOME
 *
 * @tparam T The return type for the path (defaults to std::string, can be fs::path or other string-convertible types)
 * @return Value<T> The path to XDG_DATA_HOME or the respective error
 */
template<typename T = std::string>
inline Value<T> xdg_data_home() noexcept
{
  const char* var = std::getenv("XDG_DATA_HOME");
  return_if(var, var);
  const char* home = std::getenv("HOME");
  Ensure(home, "E::HOME is undefined");
  return std::string{home} + "/.local/share";
}

/**
 * @brief Search the directories in the PATH variable for the given input file name
 *
 * @param query The file name to search for in PATH directories
 * @return Value<fs::path> The path of the found file or the respective error
 */
[[nodiscard]] inline Value<fs::path> search_path(std::string const& query)
{
  std::string env_path = Pop(ns_env::get_expected("PATH"));
  // If query is an absolute path, check if it exists directly
  if ( fs::path{query}.is_absolute() )
  {
    return fs::exists(query)?
        Value<fs::path>(query)
      : Error("E::Absolute path '{}' does not exist", query);
  }
  // Search directories in PATH
  for(fs::path directory : env_path
    | std::views::split(':')
    | std::ranges::to<std::vector<std::string>>())
  {
    fs::path path_full = directory / query;
    return_if(fs::exists(path_full), path_full);
  }
  return Error("E::File not found in PATH");
}

} // namespace ns_env

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
