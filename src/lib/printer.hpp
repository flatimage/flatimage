/**
 * @file printer.hpp
 * @author Ruan Formigoni
 * @brief Format selector and builder for dotted KEY=VALUE / JSON output
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <ostream>
#include <print>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>

#include "../db/db.hpp"
#include "../std/enum.hpp"
#include "../std/expected.hpp"

/**
 * @namespace ns_printer
 * @brief Output format selector + Printer builder for CLI read verbs
 *
 * Defines the user-facing --format selector and the fluent builder that
 * materializes a Db into either dotted KEY=VALUE lines (sysctl / git-config
 * style) or JSON. Callers navigate the structure with chained with_ns() calls
 * and assign string values via operator=. Vector assignments expand into a
 * JSON array (one indexed entry per element in the plain form). The
 * accumulated structure is rendered with json_collect() / plain_collect(), or
 * written directly to stdout via print(Format). Every leaf is a string;
 * non-string leaves are not produced by this project's Db (paths, enums, and
 * numbers are stringified before storage).
 */
namespace ns_printer
{

/**
 * @brief Output encoding requested by the user via --format=<value>
 *
 * PLAIN emits dotted KEY=VALUE lines; JSON emits the round-trip-equivalent
 * JSON form; SHORT requests the most condensed form for a command (still in
 * the dotted KEY=VALUE shape — never a bare value, since that would break
 * the project's output convention). The Format::NONE sentinel (auto-added
 * by the ENUM macro) marks "user did not pass --format" — each command
 * picks the natural default for that state (most commands treat NONE as
 * PLAIN; fim-version treats NONE and SHORT identically, both emitting
 * `version.tag=<semver>`).
 */
ENUM(Format, PLAIN, JSON, SHORT);

namespace
{

/**
 * @brief Recursively walks a JSON tree, emitting dotted KEY=VALUE lines for string leaves
 *
 * Traverses a nlohmann::json node and writes one "prefix=value" line per
 * string leaf. Object keys and array indices extend the dotted prefix (for
 * example, "bind.0.src=/foo"). Only string leaves are emitted because every
 * leaf stored via Printer is a string; other JSON types are intentionally
 * ignored.
 *
 * @param j The JSON node to walk
 * @param prefix Dotted path accumulated so far (empty at the root)
 * @param os Output stream that receives the formatted lines
 */
inline void dotted_emit(nlohmann::json const& j, std::string const& prefix, std::ostream& os)
{
  if (j.is_object())
  {
    for (auto&& [key, value] : j.items())
    {
      std::string p = prefix.empty() ? key : prefix + "." + key;
      dotted_emit(value, p, os);
    }
  }
  else if (j.is_array())
  {
    for (size_t i = 0; i < j.size(); ++i)
    {
      std::string p = prefix.empty() ? std::to_string(i) : prefix + "." + std::to_string(i);
      dotted_emit(j[i], p, os);
    }
  }
  else if (j.is_string())
  {
    os << prefix << "=" << j.get<std::string>() << "\n";
  }
}

} // namespace

/**
 * @class Printer
 * @brief Fluent builder that materializes a Db into dotted KEY=VALUE or JSON output
 *
 * Printer wraps an ns_db::Db and exposes a fluent API for building structured
 * output. with_ns() pushes a path component, operator= writes a string (or a
 * vector of strings, which expands to a JSON array) at the current path, and
 * the path is cleared after each assignment so the next chain restarts from
 * the root. The accumulated structure is rendered with plain_collect()
 * (dotted KEY=VALUE) or json_collect() (formatted JSON), or written directly
 * to stdout via print(Format). All leaves are strings.
 */
class Printer
{
  private:
    /**
     * @brief Underlying Db that stores the accumulated structure
     */
    ns_db::Db m_db;

    /**
     * @brief Current dotted path, populated by with_ns() and consumed by operator=
     *
     * Path components are pushed by each with_ns() call and cleared after every
     * operator= assignment so successive chains start from the root.
     */
    std::vector<std::string> m_path;

    /**
     * @brief Writes the given string into the Db at the current path
     *
     * Walks the Db with operator() for each path component, materializing
     * intermediate objects as needed, and assigns the value at the final
     * position. Relies on Db's defaulted copy-assignment to advance the
     * cursor (which preserves the reference_wrapper variant); the terminal
     * assignment hits the templated operator= that forwards into nlohmann::json.
     *
     * @param value String to store at the current path
     */
    void set_at_current(std::string_view value)
    {
      ns_db::Db cursor{std::reference_wrapper(m_db.data())};
      for (auto&& component : m_path) { cursor = cursor(component); }
      cursor = std::string{value};
    }

  public:
    Printer() = default;

    /**
     * @brief Pushes a path component for the next assignment
     *
     * Dots in the supplied name are replaced with `-` before the segment is
     * appended, so user-defined identifiers like a release tag (`v3.21`)
     * cannot collide with the dotted-path separator. Callers that want a
     * multi-level path emit one `with_ns()` per level. Sanitization happens
     * here (during population) so the underlying Db stores already-clean
     * keys — the JSON form and the dotted form stay bijective.
     *
     * @param name Component name to append to the current dotted path
     * @return Printer& Reference to this builder for chaining
     */
    Printer& with_ns(std::string_view name)
    {
      std::string sanitized{name};
      std::ranges::replace(sanitized, '.', '-');
      m_path.emplace_back(std::move(sanitized));
      return *this;
    }

    /**
     * @brief Assigns a string value at the current path and resets the path
     *
     * Stores the value at the path built up by preceding with_ns() calls, then
     * clears the path so subsequent chains restart from the root.
     *
     * @param value String to store
     * @return Printer& Reference to this builder for chaining further (path-reset) writes
     */
    Printer& operator=(std::string_view value)
    {
      set_at_current(value);
      m_path.clear();
      return *this;
    }

    /**
     * @brief Assigns a vector as a JSON array at the current path
     *
     * Materializes the underlying node as a JSON array and pushes each element.
     * Plain output emits one indexed line per element (path.0=v0, path.1=v1).
     * JSON output preserves the array shape (path: [v0, v1]). Empty vectors
     * still yield an empty array (no plain lines, "[]" in JSON). The path is
     * reset after the assignment so the next chain restarts from the root.
     *
     * @param values Strings to store as an array under the current path
     * @return Printer& Reference to this builder for chaining
     */
    Printer& operator=(std::vector<std::string> const& values)
    {
      ns_db::Db cursor{std::reference_wrapper(m_db.data())};
      for (auto&& component : m_path) { cursor = cursor(component); }
      cursor.data() = nlohmann::json::array();
      for (auto const& v : values) { cursor.data().push_back(v); }
      m_path.clear();
      return *this;
    }

    /**
     * @brief Grafts an existing Db sub-tree at the current path
     *
     * Replaces the node at the current path with a deep copy of the source's
     * underlying JSON. Lets callers compose pre-existing structured data
     * (e.g., embedded JSON files) into the structure without walking it
     * manually. Plain rendering walks the grafted sub-tree the same way as
     * natively-built nodes; non-string leaves are silently dropped per the
     * dotted_emit contract. The path is reset after the assignment.
     *
     * @param subtree Source Db whose JSON is grafted at the current path
     * @return Printer& Reference to this builder for chaining
     */
    Printer& operator=(ns_db::Db const& subtree)
    {
      ns_db::Db cursor{std::reference_wrapper(m_db.data())};
      for (auto&& component : m_path) { cursor = cursor(component); }
      cursor.data() = subtree.data();
      m_path.clear();
      return *this;
    }

    /**
     * @brief Assigns a vector of Db records as a JSON array at the current path
     *
     * Materializes the underlying node as a JSON array and pushes each record's
     * underlying JSON. Plain output emits the indexed-record form (path.0.field=,
     * path.1.field=, ...). JSON output preserves the array shape (path: [{...},
     * {...}]). Empty vectors yield an empty array. The path is reset after the
     * assignment.
     *
     * @param records Db records to store as an array under the current path
     * @return Printer& Reference to this builder for chaining
     */
    Printer& operator=(std::vector<ns_db::Db> const& records)
    {
      ns_db::Db cursor{std::reference_wrapper(m_db.data())};
      for (auto&& component : m_path) { cursor = cursor(component); }
      cursor.data() = nlohmann::json::array();
      for (auto const& rec : records) { cursor.data().push_back(rec.data()); }
      m_path.clear();
      return *this;
    }

    /**
     * @brief Renders the accumulated structure as dotted KEY=VALUE lines
     *
     * Walks the underlying Db and emits one "prefix.key.subkey=value" line per
     * string leaf. Object keys and array indices extend the dotted prefix.
     * Returns an empty string when the structure is empty.
     *
     * @return std::string Multi-line dotted KEY=VALUE rendering
     */
    [[nodiscard]] std::string plain_collect() const
    {
      std::ostringstream os;
      dotted_emit(m_db.data(), "", os);
      return os.str();
    }

    /**
     * @brief Serializes the accumulated structure as a formatted JSON string
     *
     * Delegates to ns_db::Db::dump(), which formats the underlying JSON with
     * 2-space indentation. Wrapped in Value<> to surface any serialization error.
     *
     * @return Value<std::string> Formatted JSON on success, or error on serialization failure
     */
    [[nodiscard]] Value<std::string> json_collect() const
    {
      return const_cast<ns_db::Db&>(m_db).dump();
    }

    /**
     * @brief Renders the accumulated structure on stdout in the requested format
     *
     * Dispatches on Format: JSON is collected and emitted with a trailing
     * newline; PLAIN (and SHORT, treated as PLAIN) is emitted verbatim — its
     * lines already terminate with '\n', so std::print suffices. Errors from
     * JSON serialization propagate via Pop. Callers that genuinely want SHORT
     * semantics (e.g., fim-version's bare-tag form) bypass Printer entirely
     * and emit the value themselves before reaching this method.
     *
     * @param format Output encoding requested by the caller
     * @return Value<void> Nothing on success, or the respective error
     */
    [[nodiscard]] Value<void> print(Format format) const
    {
      if (format == Format::JSON)
      {
        std::println("{}", Pop(json_collect(), "E::Failed to serialize structure as JSON"));
      }
      else
      {
        std::print("{}", plain_collect());
      }
      return {};
    }
};

} // namespace ns_printer

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
