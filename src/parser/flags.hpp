/**
 * @file flags.hpp
 * @author Ruan Formigoni
 * @brief Flag extraction from argument lists
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "../std/expected.hpp"
#include "../macro.hpp"
#include "../std/enum.hpp"

namespace ns_parser::ns_flags
{

/**
 * @brief Flag value type
 */
ENUM(FlagType, STRING, BOOLEAN);

/**
 * @brief Specification for a single flag
 */
struct Spec
{
  std::string name;
  FlagType type;
  bool is_required = false;
};

/**
 * @brief Parsed flags with typed accessors
 *
 * Parses an argument list in the form [flags...] [positionals...].
 * Once the first non-flag argument is encountered, all remaining arguments
 * are treated as positionals. Unknown flags are rejected. Required flags
 * that are missing produce an error.
 *
 * @code
 * auto flags = Pop(Flags::parse(args, {
 *   { .name = "--remote", .type = FlagType::STRING, .is_required = true },
 *   { .name = "--verbose", .type = FlagType::BOOLEAN },
 * }));
 * auto remote = Pop(flags.get_string("--remote"));
 * bool verbose = flags.get_bool("--verbose");
 * auto positionals = flags.get_positionals(); // everything after flags
 * @endcode
 */
class Flags
{
  private:
    std::map<std::string, std::string> m_values;
    std::vector<std::string> m_positionals;

    Flags() = default;

  public:
    /**
     * @brief Parse an argument list against flag specifications
     *
     * Arguments are processed as [flags...] [positionals...]. Once a non-flag
     * argument is hit, it and all subsequent arguments become positionals.
     *
     * @param args Arguments to parse
     * @param specs Flag specifications
     * @return Parsed Flags or error on unknown/missing flags
     */
    [[nodiscard]] static Value<Flags> parse(
        std::vector<std::string> const& args
      , std::vector<Spec> const& specs)
    {
      // Build lookup from specs
      std::map<std::string, Spec const*> spec_map;
      for(auto const& spec : specs)
      {
        spec_map[spec.name] = &spec;
      }

      Flags flags;

      for(size_t i = 0; i < args.size(); ++i)
      {
        // Explicit end-of-flags separator: everything after is positional
        if(args[i] == "--")
        {
          flags.m_positionals.assign(args.begin() + i + 1, args.end());
          break;
        }

        // First non-flag argument: everything from here is positional
        if(not args[i].starts_with("--"))
        {
          flags.m_positionals.assign(args.begin() + i, args.end());
          break;
        }

        // Split off an inline value when the token is in --name=value form.
        std::string name = args[i];
        std::optional<std::string> inline_value;
        if(auto pos = name.find('='); pos != std::string::npos)
        {
          inline_value = name.substr(pos + 1);
          name = name.substr(0, pos);
        }

        // Look up flag in specs
        auto it = spec_map.find(name);
        Ensure(it != spec_map.end(), "C::Unknown flag '{}'", name);

        auto const& spec = *(it->second);

        if(spec.type == FlagType::BOOLEAN)
        {
          Ensure(not inline_value.has_value()
            , "C::Boolean flag '{}' does not accept an inline value", name
          );
          flags.m_values[spec.name] = "true";
        }
        else if(spec.type == FlagType::STRING)
        {
          if(inline_value.has_value())
          {
            flags.m_values[spec.name] = *inline_value;
          }
          else
          {
            Ensure(i + 1 < args.size(), "C::Flag '{}' requires a value", spec.name);
            ++i;
            flags.m_values[spec.name] = args[i];
          }
        }
      }

      // Check required flags
      for(auto const& spec : specs)
      {
        Ensure(not spec.is_required or flags.m_values.contains(spec.name)
          , "C::Required flag '{}' is missing", spec.name
        );
      }

      return flags;
    }

    /**
     * @brief Get a STRING flag value
     *
     * @param name Flag name (e.g., "--remote")
     * @return The flag value or error if not found
     */
    [[nodiscard]] Value<std::string> get_string(std::string const& name) const
    {
      auto it = m_values.find(name);
      Ensure(it != m_values.end(), "C::Flag '{}' was not provided", name);
      return it->second;
    }

    /**
     * @brief Check if a BOOLEAN flag is set
     *
     * @param name Flag name (e.g., "--verbose")
     * @return true if the flag was present
     */
    [[nodiscard]] bool get_bool(std::string const& name) const
    {
      return m_values.contains(name);
    }

    /**
     * @brief Check if a flag was provided
     *
     * @param name Flag name
     * @return true if the flag was present
     */
    [[nodiscard]] bool has(std::string const& name) const
    {
      return m_values.contains(name);
    }

    /**
     * @brief Get the positional (non-flag) arguments
     *
     * @return All arguments after the last flag
     */
    [[nodiscard]] std::vector<std::string> const& get_positionals() const
    {
      return m_positionals;
    }
};

/**
 * @brief Detects whether an argv slice contains a flag.
 *
 * Matches three forms: `--long`, `--long=VALUE`, and `-S` (single-letter
 * short). Stops scanning at the POSIX `--` terminator. Does not consume
 * or mutate argv — strictly a detection probe.
 *
 * @param args Argument vector to scan.
 * @param long_name Long flag form including leading dashes (e.g., `"--output"`).
 * @param short_name Optional short flag form including the dash (e.g., `"-o"`).
 * @return true if any form of the flag is present before `--`, false otherwise.
 */
[[nodiscard]] inline bool args_contain(
    std::vector<std::string> const& args
  , std::string_view long_name
  , std::optional<std::string_view> short_name = std::nullopt)
{
  std::string const prefix = std::string{long_name} + "=";
  for(auto const& arg : args)
  {
    if(arg == "--") { return false; }
    if(arg == long_name) { return true; }
    if(arg.starts_with(prefix)) { return true; }
    if(short_name and arg == *short_name) { return true; }
  }
  return false;
}

/**
 * @brief Finds the value associated with a flag in an argv slice.
 *
 * Matches `--long VALUE` (two tokens), `--long=VALUE` (one token), and
 * `-S VALUE` (two tokens). Stops scanning at the POSIX `--` terminator.
 * Returns nullopt on miss (flag absent) or if the flag is present but no
 * value follows it (last token).
 *
 * @param args Argument vector to scan.
 * @param long_name Long flag form including leading dashes.
 * @param short_name Optional short flag form including the dash.
 * @return The flag's value if found, nullopt otherwise.
 */
[[nodiscard]] inline std::optional<std::string> args_find_value(
    std::vector<std::string> const& args
  , std::string_view long_name
  , std::optional<std::string_view> short_name = std::nullopt)
{
  std::string const prefix = std::string{long_name} + "=";
  for(size_t i = 0; i < args.size(); ++i)
  {
    auto const& arg = args[i];
    if(arg == "--") { return std::nullopt; }
    if(arg == long_name and i + 1 < args.size())
    {
      return args[i + 1];
    }
    if(arg.starts_with(prefix))
    {
      return arg.substr(prefix.size());
    }
    if(short_name and arg == *short_name and i + 1 < args.size())
    {
      return args[i + 1];
    }
  }
  return std::nullopt;
}

} // namespace ns_parser::ns_flags

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
