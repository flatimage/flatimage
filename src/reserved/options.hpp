/**
 * @file options.hpp
 * @author Ruan Formigoni
 * @brief Manages the runtime options bitfield reserved space
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <map>
#include <cstring>
#include <set>
#include <ranges>

#include "reserved.hpp"
#include "../std/enum.hpp"
#include "../std/expected.hpp"
#include "../std/vector.hpp"
#include "../lib/env.hpp"

/**
 * @namespace ns_reserved::ns_options
 * @brief Runtime options bitfield management in reserved space
 *
 * Stores boolean runtime options as a uint64_t bitfield. Each option occupies one bit;
 * the active set is read at boot to populate Flags::is_casefold / Flags::is_notify.
 * The FIM_OPTIONS environment variable (colon-separated list) overrides the persistent
 * slot per invocation.
 */
namespace ns_reserved::ns_options
{

namespace
{

namespace fs = std::filesystem;

}

// Option bits
using Bits = uint64_t;

// Options as fields
ENUM(Option,ALL,CASEFOLD,NOTIFY);

// Corresponding bit position index
inline std::map<Option,Bits> const option_mask =
{
  {Option::CASEFOLD, Bits{1} << 0},
  {Option::NOTIFY,   Bits{1} << 1},
};

/**
 * @brief Sets a bit option with the target value
 *
 * @param bits Option bits
 * @param option Option to change in the bits
 * @param value Value to set the target option
 * @return Value<void> Nothing on success, or the respective error
 */
[[nodiscard]] inline Value<void> bit_set(Bits& bits, Option const& option, bool value) noexcept
{
  auto it = option_mask.find(option);
  Ensure(it != option_mask.end(), "E::Option '{}' not found", option);
  Bits mask = it->second;
  if (value) { bits |= mask;  }
  else       { bits &= ~mask; }
  return {};
}

/**
 * @brief Creates a set of lowercase string option representations
 *
 * @param bits Option bits
 * @return std::set<std::string> The string option list
 */
[[nodiscard]] inline std::set<std::string> to_strings(Bits const& bits) noexcept
{
  std::set<std::string> out;
  for(auto&& [option,mask] : option_mask)
  {
    if(bits & mask)
    {
      std::string str = option;
      std::ranges::transform(str, str.begin(), ::tolower);
      out.insert(str);
    }
  }
  return out;
}

/**
 * @brief Write the Bits struct to the given binary
 *
 * @param path_file_binary Binary in which to write the Bits struct
 * @param bits The bits struct to write into the binary
 * @return Value<void> Nothing on success, or the respective error
 */
inline Value<void> write(fs::path const& path_file_binary, Bits const& bits) noexcept
{
  static_assert(sizeof(Bits) == sizeof(uint64_t), "Bits size must be 8 bytes");
  uint64_t offset_begin = ns_reserved::FIM_RESERVED_OFFSET_OPTIONS_BEGIN;
  uint64_t offset_end = ns_reserved::FIM_RESERVED_OFFSET_OPTIONS_END;
  return ns_reserved::write(path_file_binary, offset_begin, offset_end, reinterpret_cast<char const*>(&bits), sizeof(bits));
}

/**
 * @brief Read the Bits struct from the given binary
 *
 * @param path_file_binary Binary which to read the Bits struct from
 * @return The Bits struct on success, or the respective error
 */
inline Value<Bits> read(fs::path const& path_file_binary) noexcept
{
  static_assert(sizeof(Bits) == sizeof(uint64_t), "Bits size must be 8 bytes");
  uint64_t offset_begin = ns_reserved::FIM_RESERVED_OFFSET_OPTIONS_BEGIN;
  uint64_t size = ns_reserved::FIM_RESERVED_OFFSET_OPTIONS_END - offset_begin;
  constexpr size_t const size_bits = sizeof(Bits);
  Ensure(size_bits == size, "E::Trying to read an exceeding number of bytes: {} vs {}", size_bits, size);
  Bits bits;
  Pop(ns_reserved::read(path_file_binary, offset_begin, reinterpret_cast<char*>(&bits), size_bits));
  return bits;
}

/**
 * @brief Manages FlatImage runtime options stored in reserved space
 */
class Options
{
  private:
    fs::path m_path_file_binary;

    Value<void> set_options(Bits bits, std::set<Option> const& options, bool value)
    {
      if(options.contains(Option::NONE))
      {
        return Error("E::Invalid option 'NONE'");
      }
      if(options.contains(Option::ALL))
      {
        Ensure(options.size() <= 1, "E::Option 'all' should not be used with others");
        return this->set_all(true);
      }
      for(Option const& option : options)
      {
        Pop(bit_set(bits, option, value));
      };
      Pop(write(m_path_file_binary, bits));
      return {};
    }
  public:
    /**
     * @brief Constructs an Options manager for the given binary
     * @param path_file_binary Path to the FlatImage binary file
     */
    Options(fs::path const& path_file_binary)
      : m_path_file_binary(path_file_binary)
    {}

    /**
     * @brief Sets all options to the specified value
     * @param value True to enable all options, false to disable
     * @return Value<void> Success or error
     */
    [[nodiscard]] inline Value<void> set_all(bool value)
    {
      auto options = option_mask
        | std::views::transform([](auto&& e){ return e.first; })
        | std::views::filter([](auto&& e){ return e != Option::ALL; })
        | std::ranges::to<std::set<Option>>();
      return set_options(Bits{}, options, value);
    }

    /**
     * @brief Sets the specified options (replaces existing)
     * @param options Set of options to enable
     * @return Value<void> Success or error
     */
    [[nodiscard]] inline Value<void> set(std::set<Option> const& options)
    {
      return set_options(Bits{}, options, true);
    }

    /**
     * @brief Adds options to existing configuration
     * @param options Set of options to add
     * @return Value<void> Success or error
     */
    [[nodiscard]] inline Value<void> add(std::set<Option> const& options)
    {
      return set_options(Pop(read(m_path_file_binary)), options, true);
    }

    /**
     * @brief Removes options from existing configuration
     * @param options Set of options to remove
     * @return Value<void> Success or error
     */
    [[nodiscard]] inline Value<void> del(std::set<Option> const& options)
    {
      return set_options(Pop(read(m_path_file_binary)), options, false);
    }

    /**
     * @brief Checks if a specific option is enabled (env-aware)
     *
     * Resolution order:
     *   1. Option::NONE / Option::ALL → false (parity with Permissions::contains).
     *   2. FIM_OPTIONS env var set → parse colon-separated tokens and check membership.
     *      Empty string ("FIM_OPTIONS=") = explicit empty active set.
     *      Unknown tokens are silently ignored at this layer.
     *   3. Otherwise read the bitfield from reserved space.
     *
     * @param option Option to check
     * @return True if the option is enabled, false otherwise
     */
    [[nodiscard]] inline bool contains(Option const& option) const noexcept
    {
      return_if(option == Option::NONE or option == Option::ALL, false);
      if (auto str_env = ::ns_env::get_expected<"D">("FIM_OPTIONS"); str_env.has_value())
      {
        for(auto&& tok : ::ns_vector::from_string(*str_env, ':'))
        {
          auto parsed = Option::from_string(tok);
          if (parsed.has_value() and parsed.value() == option) return true;
        }
        return false;
      }
      Bits bits = read(m_path_file_binary).value_or(0);
      auto it = option_mask.find(option);
      return_if(it == option_mask.end(), false);
      return (bits & it->second) != 0;
    }

    /**
     * @brief Converts enabled options to string representations (persistent slot only)
     * @return Value containing a set of option names
     */
    [[nodiscard]] inline Value<std::set<std::string>> to_strings() const noexcept
    {
      return ::ns_reserved::ns_options::to_strings(Pop(read(m_path_file_binary)));
    }
};

} // namespace ns_reserved::ns_options

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
