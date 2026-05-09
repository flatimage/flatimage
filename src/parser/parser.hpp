/**
 * @file parser.hpp
 * @author Ruan Formigoni
 * @brief Parses FlatImage commands
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <cstdlib>
#include <ranges>
#include <set>
#include <string>
#include <expected>
#include <print>


#include "../macro.hpp"
#include "interface.hpp"
#include "flags.hpp"
#include "cmd/help.hpp"

/**
 * @namespace ns_parser
 * @brief FlatImage command parsing and execution engine
 *
 * Parses and executes FlatImage commands (fim-exec, fim-perms, fim-env, fim-desktop, etc.).
 * Handles argument parsing, command dispatch, and orchestrates the execution flow for all
 * user-facing FlatImage operations including boot, permissions, bindings, layers, recipes,
 * and desktop integration.
 */
namespace ns_parser
{

/**
 * @brief Enumeration of FlatImage command types
 */
ENUM(FimCommand,
  EXEC,
  ROOT,
  PERMS,
  ENV,
  DESKTOP,
  LAYER,
  BIND,
  OPTIONS,
  CAPSULE,
  BOOT,
  REMOTE,
  RECIPE,
  INSTANCE,
  OVERLAY,
  UNSHARE,
  VERSION,
  HELP
);

/**
 * @brief Convert string to FimCommand enum
 *
 * @param str Command string (e.g., "fim-exec")
 * @return Value<FimCommand> The command enum or error
 */
[[nodiscard]] inline Value<FimCommand> fim_command_from_string(std::string_view str)
{
  Ensure(str.starts_with("fim-"), "C::Unknown command: {}", str);
  return FimCommand::from_string(std::string(str.substr(4)));
}

using namespace ns_parser::ns_interface;

/**
 * @brief Vector-based argument container with pop operations
 *
 * Wraps a vector of strings to provide convenient argument parsing
 * with formatted error messages.
 */
class VecArgs
{
  private:
    std::vector<std::string> m_data;
  public:
    /**
     * @brief Constructs a VecArgs from an iterator range
     * @param begin Beginning of the argument range
     * @param end End of the argument range
     */
    VecArgs(char** begin, char** end)
    {
      if(begin != end)
      {
        m_data = std::vector<std::string>(begin,end);
      }
    }

    /**
     * @brief Pops the front element with formatted error message
     * @tparam Format Error message format string
     * @tparam Ts Types of format arguments
     * @param ts Format arguments
     * @return Value containing the popped string or error
     */
    template<ns_string::static_string Format, typename... Ts>
    Value<std::string> pop_front(Ts&&... ts)
    {
      if(m_data.empty())
      {
        if constexpr (sizeof...(Ts) > 0)
        {
          return Error(Format, ns_string::to_string(ts)...);
        }
        else
        {
          return Error(Format.data);
        }
      }
      std::string item = m_data.front();
      m_data.erase(m_data.begin());
      return item;
    }

    /**
     * @brief Returns a const reference to the underlying data
     * @return Const reference to the vector of strings
     */
    std::vector<std::string> const& data()
    {
      return m_data;
    }

    /**
     * @brief Returns the number of arguments
     * @return Size of the argument vector
     */
    size_t size()
    {
      return m_data.size();
    }

    /**
     * @brief Checks if the argument vector is empty
     * @return True if empty, false otherwise
     */
    bool empty()
    {
      return m_data.empty();
    }

    /**
     * @brief Clears all arguments
     */
    void clear()
    {
      m_data.clear();
    }
};


/**
 * @brief Parses a single bind token of the form <src>:<dst>:<mode>
 *
 * The token must contain exactly two ':' separators, with non-empty src,
 * dst, and mode parts. Mode is decoded via ns_db::ns_bind::Type::from_string
 * (accepts ro, rw, dev). Source / destination paths containing literal ':'
 * are not supported (matches docker convention).
 *
 * @param tok Token to parse
 * @return Value<CmdBind::Binding> Parsed binding or descriptive error
 */
[[nodiscard]] inline Value<std::pair<Format, std::vector<std::string>>>
  parse_format_args(std::vector<std::string> const& args)
{
  auto flags = Pop(ns_flags::Flags::parse(args, {
    { .name = "--format", .type = ns_flags::FlagType::STRING },
  }));
  Format format = Format::NONE;
  if (flags.has("--format"))
  {
    format = Pop(Format::from_string(Pop(flags.get_string("--format"))), "C::Invalid format");
    Ensure(format != Format::NONE, "C::Invalid format value");
  }
  return std::make_pair(format, flags.get_positionals());
}


[[nodiscard]] inline Value<CmdBind::Binding> parse_binding(std::string_view tok)
{
  auto first = tok.find(':');
  auto second = (first == std::string_view::npos) ? std::string_view::npos : tok.find(':', first + 1);
  auto third = (second == std::string_view::npos) ? std::string_view::npos : tok.find(':', second + 1);
  if ( first == std::string_view::npos
    or second == std::string_view::npos
    or third != std::string_view::npos )
  {
    return Error("C::Invalid binding '{}' — expected <src>:<dst>:<mode>", tok);
  }
  std::string_view src = tok.substr(0, first);
  std::string_view dst = tok.substr(first + 1, second - first - 1);
  std::string_view mode = tok.substr(second + 1);
  if (src.empty() or dst.empty() or mode.empty())
  {
    return Error("C::Invalid binding '{}' — expected <src>:<dst>:<mode>", tok);
  }
  auto type = Pop(ns_db::ns_bind::Type::from_string(std::string{mode}), "C::Invalid bind type");
  return CmdBind::Binding{
    .type = type,
    .path_src = std::filesystem::path{src},
    .path_dst = std::filesystem::path{dst}
  };
}


/**
 * @brief Parses FlatImage commands
 *
 * @param argc Argument counter
 * @param argv Argument vector
 * @return Value<CmdType> The parsed command or the respective error
 */
[[nodiscard]] inline Value<CmdType> parse(int argc , char** argv)
{
  if ( argc < 2 or not std::string_view{argv[1]}.starts_with("fim-"))
  {
    return CmdNone{};
  }

  VecArgs args(argv+1, argv+argc);

  // Get command string and convert to enum
  std::string cmd_str = Pop(args.pop_front<"C::Missing fim- command">());
  FimCommand cmd = Pop(fim_command_from_string(cmd_str), "C::Invalid fim command");

  switch(cmd)
  {
    case FimCommand::EXEC:
    {
      // Parse optional --uid and --gid flags
      auto flags = Pop(ns_flags::Flags::parse(args.data(), {
        { .name = "--uid", .type = ns_flags::FlagType::STRING },
        { .name = "--gid", .type = ns_flags::FlagType::STRING },
      }));
      auto positionals = flags.get_positionals();
      Ensure(not positionals.empty(), "C::Incorrect number of arguments for fim-exec");
      std::string program = positionals.front();
      std::vector<std::string> exec_args(positionals.begin() + 1, positionals.end());
      // Parse uid/gid values
      std::optional<mode_t> uid;
      std::optional<mode_t> gid;
      if(flags.has("--uid"))
      {
        auto str_uid = Pop(flags.get_string("--uid"));
        uid = Try(std::stoul(str_uid), "C::Invalid UID value");
      }
      if(flags.has("--gid"))
      {
        auto str_gid = Pop(flags.get_string("--gid"));
        gid = Try(std::stoul(str_gid), "C::Invalid GID value");
      }
      args.clear();
      return CmdType(CmdExec{
        .uid = uid,
        .gid = gid,
        .program = std::move(program),
        .args = std::move(exec_args),
      });
    }

    case FimCommand::ROOT:
    {
      CmdRootOp op = Pop(
          CmdRootOp::from_string(Pop(args.pop_front<"C::Missing subcommand for fim-root (builder,system). See fim-help root">()))
        , "C::Invalid root subcommand"
      );

      CmdRoot cmd_root;
      switch(op)
      {
        case CmdRootOp::BUILDER:
          cmd_root.sub_cmd = CmdRoot::Builder{.args = args.data()};
          args.clear();
          break;

        case CmdRootOp::SYSTEM:
        {
          return_if(args.empty()
            , Error("C::Missing op for 'fim-root system' (list,use,show)")
          );
          CmdRootSystemOp sys_op = Pop(
              CmdRootSystemOp::from_string(Pop(args.pop_front<"C::Missing system operation">()))
            , "C::Invalid system operation"
          );
          switch(sys_op)
          {
            case CmdRootSystemOp::LIST:
            {
              auto [format, positionals] = Pop(parse_format_args(args.data()));
              Ensure(positionals.empty(), "C::Trailing arguments for fim-root system list: {}", positionals);
              args.clear();
              cmd_root.sub_cmd = CmdRoot::SystemList{.format = format};
            }
            break;
            case CmdRootSystemOp::USE:
              return_if(args.size() != 1
                , Error("C::'fim-root system use' takes exactly one argument: <name>")
              );
              cmd_root.sub_cmd = CmdRoot::SystemUse{.name = args.data().front()};
              args.clear();
              break;
            case CmdRootSystemOp::SHOW:
            {
              auto [format, positionals] = Pop(parse_format_args(args.data()));
              Ensure(positionals.empty(), "C::Trailing arguments for fim-root system show: {}", positionals);
              args.clear();
              cmd_root.sub_cmd = CmdRoot::SystemShow{.format = format};
            }
            break;
            case CmdRootSystemOp::NONE:
              return Error("C::Invalid system operation");
          }
          break;
        }

        case CmdRootOp::NONE:
          return Error("C::Invalid root subcommand");
      }
      return CmdType(cmd_root);
    }

    // Configure permissions for the container
    case FimCommand::PERMS:
    {
      // Get op
      CmdPermsOp op = Pop(
        CmdPermsOp::from_string(Pop(args.pop_front<"C::Missing op for fim-perms (add,del,list,set,clear)">())), "C::Invalid perms operation"
      );
      auto f_process_permissions = [&] -> Value<std::set<CmdPerms::Permission>>
      {
        auto const& tokens = args.data();
        Ensure(not tokens.empty(), "C::No arguments for '{}' command", op.lower());
        std::set<CmdPerms::Permission> permissions;
        for(auto const& tok : tokens)
        {
          permissions.insert(Pop(CmdPerms::Permission::from_string(tok), "C::Invalid permission"));
        }
        args.clear();
        return permissions;
      };
      // Process Ops
      CmdPerms cmd_perms;
      switch(op)
      {
        case CmdPermsOp::SET:
        {
          cmd_perms.sub_cmd = CmdPerms::Set { .permissions = Pop(f_process_permissions(), "C::Failed to process permissions") };
        }
        break;
        case CmdPermsOp::ADD:
        {
          cmd_perms.sub_cmd = CmdPerms::Add { .permissions = Pop(f_process_permissions(), "C::Failed to process permissions") };
        }
        break;
        case CmdPermsOp::DEL:
        {
          cmd_perms.sub_cmd = CmdPerms::Del { .permissions = Pop(f_process_permissions(), "C::Failed to process permissions") };
        }
        break;
        case CmdPermsOp::LIST:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-perms list: {}", positionals);
          args.clear();
          cmd_perms.sub_cmd = CmdPerms::List{.format = format};
        }
        break;
        case CmdPermsOp::CLEAR:
        {
          cmd_perms.sub_cmd = CmdPerms::Clear{};
        }
        break;
        case CmdPermsOp::NONE:
        {
          return Error("C::Invalid operation for permissions");
        }
      }
      // Check for trailing arguments
      Ensure(args.empty(),"C::Trailing arguments for fim-perms: {}", args.data());
      return CmdType{cmd_perms};
    }

    // Configure environment
    case FimCommand::ENV:
    {
      // Get op
      CmdEnvOp op = Pop(
        CmdEnvOp::from_string(Pop(args.pop_front<"C::Missing op for 'fim-env' (add,del,list,set,clear)">())), "C::Invalid env operation"
      );
      // Gather arguments with key/values if any
      auto f_process_variables = [&] -> Value<std::vector<std::string>>
      {
        Ensure(not args.empty(),"C::Missing arguments for '{}'", op.lower());
        std::vector<std::string> out = args.data();
        args.clear();
        return out;
      };
      // Process command
      CmdEnv cmd_env;
      switch(op)
      {
        case CmdEnvOp::SET:
        {
          cmd_env.sub_cmd = CmdEnv::Set { .variables = Pop(f_process_variables(), "C::Failed to process variables") };
        }
        break;
        case CmdEnvOp::ADD:
        {
          cmd_env.sub_cmd = CmdEnv::Add { .variables = Pop(f_process_variables(), "C::Failed to process variables") };
        }
        break;
        case CmdEnvOp::DEL:
        {
          cmd_env.sub_cmd = CmdEnv::Del { .variables = Pop(f_process_variables(), "C::Failed to process variables") };
        }
        break;
        case CmdEnvOp::LIST:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-env list: {}", positionals);
          args.clear();
          cmd_env.sub_cmd = CmdEnv::List{.format = format};
        }
        break;
        case CmdEnvOp::CLEAR:
        {
          cmd_env.sub_cmd = CmdEnv::Clear{};
        }
        break;
        case CmdEnvOp::NONE:
        {
          return Error("C::Invalid operation for environment");
        }
      }
      // Check for trailing arguments
      Ensure(args.empty(),"C::Trailing arguments for fim-env: {}", args.data());
      // Check if is other command with valid args
      return CmdType{cmd_env};
    }

    // Configure desktop
    case FimCommand::DESKTOP:
    {
      CmdDesktop cmd;
      // First sub-token: sub-noun
      CmdDesktopOp op = Pop(CmdDesktopOp::from_string(
        Pop(args.pop_front<"C::Missing sub-noun for 'fim-desktop' (entry,icon,integrations,manifest,mimetype)">())
      ), "C::Invalid desktop sub-noun");
      // Second sub-token: verb
      CmdDesktopVerb verb = Pop(CmdDesktopVerb::from_string(
        Pop(args.pop_front<"C::Missing verb for 'fim-desktop' (set,show,clear)">())
      ), "C::Invalid desktop verb");

      switch(op)
      {
        case CmdDesktopOp::MANIFEST:
        {
          CmdDesktop::Manifest manifest;
          switch(verb)
          {
            case CmdDesktopVerb::SET:
              manifest.sub_cmd = CmdDesktop::Manifest::Set{
                .path_file_json = Pop(args.pop_front<"C::Missing path for 'manifest set' (/path/to/file.json)">())
              };
              break;
            case CmdDesktopVerb::SHOW:
            {
              auto [format, positionals] = Pop(parse_format_args(args.data()));
              Ensure(positionals.empty(), "C::Trailing arguments for fim-desktop manifest show: {}", positionals);
              args.clear();
              manifest.sub_cmd = CmdDesktop::Manifest::Show{.format = format};
            }
            break;
            case CmdDesktopVerb::CLEAR:
              manifest.sub_cmd = CmdDesktop::Manifest::Clear{};
              break;
            case CmdDesktopVerb::NONE: return Error("C::Invalid manifest verb");
          }
          cmd.sub_cmd = manifest;
        }
        break;
        case CmdDesktopOp::INTEGRATIONS:
        {
          CmdDesktop::Integrations integrations;
          switch(verb)
          {
            case CmdDesktopVerb::SET:
            {
              auto const& tokens = args.data();
              Ensure(not tokens.empty(),
                "C::'integrations set' requires at least one item (entry, mimetype, icon)");
              std::set<ns_db::ns_desktop::IntegrationItem> items;
              for (auto const& tok : tokens)
              {
                auto item = Pop(ns_db::ns_desktop::IntegrationItem::from_string(tok),
                  "C::Invalid integration item");
                Ensure(item != ns_db::ns_desktop::IntegrationItem::NONE,
                  "C::Invalid integration item: '{}' is not a valid item (use entry, mimetype, or icon)", tok);
                items.insert(item);
              }
              integrations.sub_cmd = CmdDesktop::Integrations::Set{ .items = std::move(items) };
              args.clear();
              break;
            }
            case CmdDesktopVerb::SHOW:
            {
              auto [format, positionals] = Pop(parse_format_args(args.data()));
              Ensure(positionals.empty(), "C::Trailing arguments for fim-desktop integrations show: {}", positionals);
              args.clear();
              integrations.sub_cmd = CmdDesktop::Integrations::Show{.format = format};
            }
            break;
            case CmdDesktopVerb::CLEAR:
              integrations.sub_cmd = CmdDesktop::Integrations::Clear{};
              break;
            case CmdDesktopVerb::NONE: return Error("C::Invalid integrations verb");
          }
          cmd.sub_cmd = integrations;
        }
        break;
        case CmdDesktopOp::ENTRY:
        {
          CmdDesktop::Entry entry;
          switch(verb)
          {
            case CmdDesktopVerb::SET:
              entry.sub_cmd = CmdDesktop::Entry::Set{
                .path_file_desktop = Pop(args.pop_front<"C::Missing path for 'entry set' (/path/to/file.desktop)">())
              };
              break;
            case CmdDesktopVerb::SHOW:
            {
              auto [format, positionals] = Pop(parse_format_args(args.data()));
              Ensure(positionals.empty(), "C::Trailing arguments for fim-desktop entry show: {}", positionals);
              args.clear();
              entry.sub_cmd = CmdDesktop::Entry::Show{.format = format};
            }
            break;
            case CmdDesktopVerb::CLEAR:
              entry.sub_cmd = CmdDesktop::Entry::Clear{};
              break;
            case CmdDesktopVerb::NONE: return Error("C::Invalid entry verb");
          }
          cmd.sub_cmd = entry;
        }
        break;
        case CmdDesktopOp::MIMETYPE:
        {
          CmdDesktop::Mimetype mimetype;
          switch(verb)
          {
            case CmdDesktopVerb::SET:
              mimetype.sub_cmd = CmdDesktop::Mimetype::Set{
                .path_file_xml = Pop(args.pop_front<"C::Missing path for 'mimetype set' (/path/to/file.xml)">())
              };
              break;
            case CmdDesktopVerb::SHOW:
            {
              auto [format, positionals] = Pop(parse_format_args(args.data()));
              Ensure(positionals.empty(), "C::Trailing arguments for fim-desktop mimetype show: {}", positionals);
              args.clear();
              mimetype.sub_cmd = CmdDesktop::Mimetype::Show{.format = format};
            }
            break;
            case CmdDesktopVerb::CLEAR:
              mimetype.sub_cmd = CmdDesktop::Mimetype::Clear{};
              break;
            case CmdDesktopVerb::NONE: return Error("C::Invalid mimetype verb");
          }
          cmd.sub_cmd = mimetype;
        }
        break;
        case CmdDesktopOp::ICON:
        {
          CmdDesktop::Icon icon;
          switch(verb)
          {
            case CmdDesktopVerb::SET:
              icon.sub_cmd = CmdDesktop::Icon::Set{
                .path_file_icon = Pop(args.pop_front<"C::Missing path for 'icon set' (/path/to/file.png|svg|jpg)">())
              };
              break;
            case CmdDesktopVerb::SHOW:
            {
              auto [format, positionals] = Pop(parse_format_args(args.data()));
              Ensure(positionals.empty(), "C::Trailing arguments for fim-desktop icon show: {}", positionals);
              args.clear();
              icon.sub_cmd = CmdDesktop::Icon::Show{.format = format};
            }
            break;
            case CmdDesktopVerb::CLEAR:
              icon.sub_cmd = CmdDesktop::Icon::Clear{};
              break;
            case CmdDesktopVerb::NONE: return Error("C::Invalid icon verb");
          }
          cmd.sub_cmd = icon;
        }
        break;
        case CmdDesktopOp::NONE: return Error("C::Invalid desktop sub-noun");
      }
      Ensure(args.empty(),"C::Trailing arguments for fim-desktop: {}", args.data());
      return CmdType(cmd);
    }

    // Manage layers
    case FimCommand::LAYER:
    {
      CmdLayer cmd;
      // First sub-token: sub-resource (overlay | stack)
      CmdLayerOp op = Pop(CmdLayerOp::from_string(
        Pop(args.pop_front<"C::Missing sub-resource for 'fim-layer' (overlay,stack)">())
      ), "C::Invalid fim-layer sub-resource");

      switch(op)
      {
        case CmdLayerOp::OVERLAY:
        {
          CmdLayer::Overlay overlay;
          CmdLayerOverlayOp verb = Pop(CmdLayerOverlayOp::from_string(
            Pop(args.pop_front<"C::Missing verb for 'fim-layer overlay' (save)">())
          ), "C::Invalid fim-layer overlay verb");

          switch(verb)
          {
            case CmdLayerOverlayOp::SAVE:
            {
              auto flags = Pop(ns_flags::Flags::parse(args.data(), {
                { .name = "--from", .type = ns_flags::FlagType::STRING },
                { .name = "--to",   .type = ns_flags::FlagType::STRING },
              }), "C::Failed to parse flags for 'fim-layer overlay save'");
              auto positionals = flags.get_positionals();
              Ensure(positionals.empty(),
                "C::Trailing positional arguments for 'fim-layer overlay save': {}", positionals);
              CmdLayer::Overlay::Save save;
              if (flags.has("--from"))
              {
                save.path_from = fs::path{Pop(flags.get_string("--from"))};
              }
              if (flags.has("--to"))
              {
                save.path_to = fs::path{Pop(flags.get_string("--to"))};
              }
              args.clear();
              overlay.sub_cmd = save;
            }
            break;
            case CmdLayerOverlayOp::NONE: return Error("C::Invalid fim-layer overlay verb");
          }
          cmd.sub_cmd = overlay;
        }
        break;
        case CmdLayerOp::STACK:
        {
          CmdLayer::Stack stack;
          CmdLayerStackOp verb = Pop(CmdLayerStackOp::from_string(
            Pop(args.pop_front<"C::Missing verb for 'fim-layer stack' (add,list)">())
          ), "C::Invalid fim-layer stack verb");

          switch(verb)
          {
            case CmdLayerStackOp::ADD:
            {
              stack.sub_cmd = CmdLayer::Stack::Add{
                .path_file_src = Pop(args.pop_front<"C::Missing path for 'stack add' (/path/to/file.layer)">())
              };
            }
            break;
            case CmdLayerStackOp::LIST:
            {
              auto [format, positionals] = Pop(parse_format_args(args.data()));
              Ensure(positionals.empty(), "C::Trailing arguments for fim-layer stack list: {}", positionals);
              args.clear();
              stack.sub_cmd = CmdLayer::Stack::List{.format = format};
            }
            break;
            case CmdLayerStackOp::NONE: return Error("C::Invalid fim-layer stack verb");
          }
          cmd.sub_cmd = stack;
        }
        break;
        case CmdLayerOp::NONE: return Error("C::Invalid fim-layer sub-resource");
      }
      Ensure(args.empty(), "C::Trailing arguments for fim-layer: {}", args.data());
      return CmdType(cmd);
    }

    // Bind a path or device to inside the flatimage
    case FimCommand::BIND:
    {
      // Create command
      CmdBind cmd;
      // Check op
      CmdBindOp op = Pop(
        CmdBindOp::from_string(Pop(args.pop_front<"C::Missing op for 'fim-bind' command (add,clear,del,list,set)">())) , "C::Invalid bind operation"
      );
      // Process command
      switch(op)
      {
        case CmdBindOp::ADD:
        {
          auto const& tokens = args.data();
          Ensure(not tokens.empty(), "C::'add' requires at least one binding (<src>:<dst>:<mode>)");
          std::vector<CmdBind::Binding> bindings;
          bindings.reserve(tokens.size());
          for (auto const& tok : tokens)
          {
            bindings.push_back(Pop(parse_binding(tok)));
          }
          cmd.sub_cmd = CmdBind::Add{ .bindings = std::move(bindings) };
          args.clear();
        }
        break;
        case CmdBindOp::CLEAR:
        {
          cmd.sub_cmd = CmdBind::Clear{};
          Ensure(args.empty(),"C::'clear' command takes no arguments");
        }
        break;
        case CmdBindOp::DEL:
        {
          std::string str_index = Pop(args.pop_front<"C::Incorrect number of arguments for 'del' (<index>)">());
          Ensure(std::ranges::all_of(str_index, ::isdigit)
            , "C::Index argument for 'del' is not a number"
          );
          cmd.sub_cmd = CmdBind::Del
          {
            .index = Try(std::stoull(str_index), "C::Invalid index")
          };
          Ensure(args.empty(),"C::Incorrect number of arguments for 'del' (<index>)");
        }
        break;
        case CmdBindOp::LIST:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-bind list: {}", positionals);
          args.clear();
          cmd.sub_cmd = CmdBind::List{.format = format};
        }
        break;
        case CmdBindOp::SET:
        {
          auto const& tokens = args.data();
          Ensure(not tokens.empty(), "C::'set' requires at least one binding (<src>:<dst>:<mode>)");
          std::vector<CmdBind::Binding> bindings;
          bindings.reserve(tokens.size());
          for (auto const& tok : tokens)
          {
            bindings.push_back(Pop(parse_binding(tok)));
          }
          cmd.sub_cmd = CmdBind::Set{ .bindings = std::move(bindings) };
          args.clear();
        }
        break;
        case CmdBindOp::NONE: return Error("C::Invalid operation for bind");
      }
      return CmdType(cmd);
    }

    // Configure runtime options (boolean flags: casefold, notify)
    case FimCommand::OPTIONS:
    {
      using Option = ns_reserved::ns_options::Option;
      // Get op
      CmdOptionsOp op = Pop(
        CmdOptionsOp::from_string(Pop(args.pop_front<"C::Missing op for fim-options (add,del,list,set,clear)">())), "C::Invalid options operation"
      );
      auto f_process_options = [&] -> Value<std::set<Option>>
      {
        auto const& tokens = args.data();
        Ensure(not tokens.empty(), "C::No arguments for '{}' command", op.lower());
        std::set<Option> options;
        for(auto const& tok : tokens)
        {
          auto option = Pop(Option::from_string(tok), "C::Invalid option");
          Ensure(option != Option::NONE, "C::Invalid option: 'none' is not a valid item");
          options.insert(option);
        }
        args.clear();
        return options;
      };
      // Process Ops
      CmdOptions cmd_options;
      switch(op)
      {
        case CmdOptionsOp::SET:
        {
          cmd_options.sub_cmd = CmdOptions::Set { .options = Pop(f_process_options(), "C::Failed to process options") };
        }
        break;
        case CmdOptionsOp::ADD:
        {
          cmd_options.sub_cmd = CmdOptions::Add { .options = Pop(f_process_options(), "C::Failed to process options") };
        }
        break;
        case CmdOptionsOp::DEL:
        {
          cmd_options.sub_cmd = CmdOptions::Del { .options = Pop(f_process_options(), "C::Failed to process options") };
        }
        break;
        case CmdOptionsOp::LIST:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-options list: {}", positionals);
          args.clear();
          cmd_options.sub_cmd = CmdOptions::List{.format = format};
        }
        break;
        case CmdOptionsOp::CLEAR:
        {
          cmd_options.sub_cmd = CmdOptions::Clear{};
        }
        break;
        case CmdOptionsOp::NONE:
        {
          return Error("C::Invalid operation for options");
        }
      }
      // Check for trailing arguments
      Ensure(args.empty(),"C::Trailing arguments for fim-options: {}", args.data());
      return CmdType{cmd_options};
    }

    // Configure userspace capsules brought into the sandbox (e.g. host GPU stack)
    case FimCommand::CAPSULE:
    {
      using Capsule = ns_reserved::ns_capsules::Capsule;
      // Get op
      CmdCapsuleOp op = Pop(
        CmdCapsuleOp::from_string(Pop(args.pop_front<"C::Missing op for fim-capsule (add,del,list,set,clear)">())), "C::Invalid capsule operation"
      );
      auto f_process_capsules = [&] -> Value<std::set<Capsule>>
      {
        auto const& tokens = args.data();
        Ensure(not tokens.empty(), "C::No arguments for '{}' command", op.lower());
        std::set<Capsule> capsules;
        for(auto const& tok : tokens)
        {
          auto capsule = Pop(Capsule::from_string(tok), "C::Invalid capsule");
          Ensure(capsule != Capsule::NONE, "C::Invalid capsule: 'none' is not a valid item");
          capsules.insert(capsule);
        }
        args.clear();
        return capsules;
      };
      // Process Ops
      CmdCapsule cmd_capsule;
      switch(op)
      {
        case CmdCapsuleOp::SET:
        {
          cmd_capsule.sub_cmd = CmdCapsule::Set { .capsules = Pop(f_process_capsules(), "C::Failed to process capsules") };
        }
        break;
        case CmdCapsuleOp::ADD:
        {
          cmd_capsule.sub_cmd = CmdCapsule::Add { .capsules = Pop(f_process_capsules(), "C::Failed to process capsules") };
        }
        break;
        case CmdCapsuleOp::DEL:
        {
          cmd_capsule.sub_cmd = CmdCapsule::Del { .capsules = Pop(f_process_capsules(), "C::Failed to process capsules") };
        }
        break;
        case CmdCapsuleOp::LIST:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-capsule list: {}", positionals);
          args.clear();
          cmd_capsule.sub_cmd = CmdCapsule::List{.format = format};
        }
        break;
        case CmdCapsuleOp::CLEAR:
        {
          cmd_capsule.sub_cmd = CmdCapsule::Clear{};
        }
        break;
        case CmdCapsuleOp::NONE:
        {
          return Error("C::Invalid operation for capsule");
        }
      }
      // Check for trailing arguments
      Ensure(args.empty(),"C::Trailing arguments for fim-capsule: {}", args.data());
      return CmdType{cmd_capsule};
    }

    // Set the default startup command
    case FimCommand::BOOT:
    {
      // Check op
      CmdBootOp op = Pop(CmdBootOp::from_string(
        Pop(args.pop_front<"C::Missing op for 'fim-boot' (<set|show|clear>)">())
      ), "C::Invalid boot operation");
      // Build command
      CmdBoot cmd_boot;
      switch(op)
      {
        case CmdBootOp::SET:
        {
          cmd_boot.sub_cmd = CmdBoot::Set {
            .program = Pop(args.pop_front<"C::Missing program for 'set' operation">()),
            .args = args.data()
          };
          args.clear();
        }
        break;
        case CmdBootOp::SHOW:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-boot show: {}", positionals);
          args.clear();
          cmd_boot.sub_cmd = CmdBoot::Show{.format = format};
        }
        break;
        case CmdBootOp::CLEAR:
        {
          cmd_boot.sub_cmd = CmdBoot::Clear{};
        }
        break;
        case CmdBootOp::NONE: return Error("C::Invalid boot operation");
      }
      // Check for trailing arguments
      Ensure(args.empty(),"C::Trailing arguments for fim-boot: {}", args.data());
      return cmd_boot;
    }

    // Set, show, or clear the remote URL
    case FimCommand::REMOTE:
    {
      // Check op
      CmdRemoteOp op = Pop(CmdRemoteOp::from_string(
        Pop(args.pop_front<"C::Missing op for 'fim-remote' (<set|show|clear>)">())
      ), "C::Invalid remote operation");
      // Build command
      CmdRemote cmd_remote;
      switch(op)
      {
        case CmdRemoteOp::SET:
        {
          cmd_remote.sub_cmd = CmdRemote::Set {
            .url = Pop(args.pop_front<"C::Missing URL for 'set' operation">())
          };
        }
        break;
        case CmdRemoteOp::SHOW:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-remote show: {}", positionals);
          args.clear();
          cmd_remote.sub_cmd = CmdRemote::Show{.format = format};
        }
        break;
        case CmdRemoteOp::CLEAR:
        {
          cmd_remote.sub_cmd = CmdRemote::Clear{};
        }
        break;
        case CmdRemoteOp::NONE: return Error("C::Invalid remote operation");
      }
      // Check for trailing arguments
      Ensure(args.empty(),"C::Trailing arguments for fim-remote: {}", args.data());
      return cmd_remote;
    }

    // Fetch and install recipes
    case FimCommand::RECIPE:
    {
      // Check op
      CmdRecipeOp op = Pop(CmdRecipeOp::from_string(
        Pop(args.pop_front<"C::Missing op for 'fim-recipe' (<fetch|info|install|list>)">())
      ), "C::Invalid recipe operation");
      // Build command
      CmdRecipe cmd_recipe;
      switch(op)
      {
        case CmdRecipeOp::FETCH:
        {
          cmd_recipe.sub_cmd = CmdRecipe::Fetch{};
        }
        break;
        case CmdRecipeOp::INFO:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(not positionals.empty(), "C::Missing recipes for 'info'");
          args.clear();
          cmd_recipe.sub_cmd = CmdRecipe::Info { .recipes = std::move(positionals), .format = format };
        }
        break;
        case CmdRecipeOp::INSTALL:
        {
          std::vector<std::string> recipes = args.data();
          Ensure(not recipes.empty(), "C::Missing recipes for 'install'");
          args.clear();
          cmd_recipe.sub_cmd = CmdRecipe::Install { .recipes = std::move(recipes) };
        }
        break;
        case CmdRecipeOp::LIST:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-recipe list: {}", positionals);
          args.clear();
          cmd_recipe.sub_cmd = CmdRecipe::List{.format = format};
        }
        break;
        case CmdRecipeOp::NONE: return Error("C::Invalid recipe operation");
      }
      // Check for trailing arguments
      Ensure(args.empty(),"C::Trailing arguments for fim-recipe: {}", args.data());
      return cmd_recipe;
    }

    // Run a command in an existing instance
    case FimCommand::INSTANCE:
    {
      constexpr ns_string::static_string msg = "C::Missing op for 'fim-instance' (<exec|list>)";
      CmdInstanceOp op = Pop(CmdInstanceOp::from_string(Pop(args.pop_front<msg>())), "C::Invalid instance operation");
      CmdInstance cmd;
      switch(op)
      {
        case CmdInstanceOp::EXEC:
        {
          std::string str_id = Pop(args.pop_front<"C::Missing 'id' argument for 'fim-instance'">());
          Ensure(std::ranges::all_of(str_id, ::isdigit), "C::Id argument must be a digit");
          Ensure(not args.empty(),"C::Missing 'cmd' argument for 'fim-instance'");
          cmd.sub_cmd = CmdInstance::Exec
          {
            .id = Try(std::stoi(str_id), "C::Invalid instance ID"),
            .args = args.data(),
          };
          args.clear();
        }
        break;
        case CmdInstanceOp::LIST:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-instance list: {}", positionals);
          args.clear();
          cmd.sub_cmd = CmdInstance::List{.format = format};
        }
        break;
        case CmdInstanceOp::NONE: return Error("C::Invalid instance operation");
      }
      Ensure(args.empty(),"C::Trailing arguments for fim-instance: {}", args.data());
      return CmdType(cmd);
    }

    // Select, show, or clear the current overlay filesystem
    case FimCommand::OVERLAY:
    {
      constexpr ns_string::static_string msg = "C::Missing op for 'fim-overlay' (<clear|set|show>)";
      // Get op
      CmdOverlayOp op = Pop(CmdOverlayOp::from_string(Pop(args.pop_front<msg>())), "C::Invalid overlay operation");
      // Build command
      CmdOverlay cmd;
      switch(op)
      {
        case CmdOverlayOp::CLEAR:
        {
          cmd.sub_cmd = CmdOverlay::Clear{};
        }
        break;
        case CmdOverlayOp::SET:
        {
          cmd.sub_cmd = CmdOverlay::Set
          {
            .overlay = Pop(ns_reserved::ns_overlay::OverlayType::from_string(
              Pop(args.pop_front<"C::Missing argument for 'set'">())
            ), "C::Invalid overlay type")
          };
        }
        break;
        case CmdOverlayOp::SHOW:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-overlay show: {}", positionals);
          args.clear();
          cmd.sub_cmd = CmdOverlay::Show{.format = format};
        }
        break;
        case CmdOverlayOp::NONE:
        {
          return Error("C::Invalid operation for fim-overlay");
        }
      }
      Ensure(args.empty(),"C::Trailing arguments for fim-overlay: {}", args.data());
      return CmdType(cmd);
    }

    // Configure unshare namespace options
    case FimCommand::UNSHARE:
    {
      // Get op
      CmdUnshareOp op = Pop(
        CmdUnshareOp::from_string(Pop(args.pop_front<"C::Missing op for fim-unshare (add,clear,del,list,set)">())), "C::Invalid unshare operation"
      );
      auto f_process_unshares = [&] -> Value<std::set<CmdUnshare::Unshare>>
      {
        auto const& tokens = args.data();
        Ensure(not tokens.empty(), "C::No arguments for '{}' command", op.lower());
        std::set<CmdUnshare::Unshare> unshares;
        for(auto const& tok : tokens)
        {
          unshares.insert(Pop(CmdUnshare::Unshare::from_string(tok), "C::Invalid unshare option"));
        }
        args.clear();
        return unshares;
      };
      // Process Ops
      CmdUnshare cmd_unshare;
      switch(op)
      {
        case CmdUnshareOp::SET:
        {
          cmd_unshare.sub_cmd = CmdUnshare::Set { .unshares = Pop(f_process_unshares(), "C::Failed to process unshare options") };
        }
        break;
        case CmdUnshareOp::ADD:
        {
          cmd_unshare.sub_cmd = CmdUnshare::Add { .unshares = Pop(f_process_unshares(), "C::Failed to process unshare options") };
        }
        break;
        case CmdUnshareOp::DEL:
        {
          cmd_unshare.sub_cmd = CmdUnshare::Del { .unshares = Pop(f_process_unshares(), "C::Failed to process unshare options") };
        }
        break;
        case CmdUnshareOp::LIST:
        {
          auto [format, positionals] = Pop(parse_format_args(args.data()));
          Ensure(positionals.empty(), "C::Trailing arguments for fim-unshare list: {}", positionals);
          args.clear();
          cmd_unshare.sub_cmd = CmdUnshare::List{.format = format};
        }
        break;
        case CmdUnshareOp::CLEAR:
        {
          cmd_unshare.sub_cmd = CmdUnshare::Clear{};
        }
        break;
        case CmdUnshareOp::NONE:
        {
          return Error("C::Invalid operation for unshare");
        }
      }
      // Check for trailing arguments
      Ensure(args.empty(),"C::Trailing arguments for fim-unshare: {}", args.data());
      return CmdType{cmd_unshare};
    }

    case FimCommand::VERSION:
    {
      auto [format, positionals] = Pop(parse_format_args(args.data()));
      Ensure(positionals.empty(), "C::Trailing arguments for fim-version: {}", positionals);
      args.clear();
      return CmdType(CmdVersion{.sub_cmd = CmdVersion::Show{.format = format}});
    }

    // Use the default startup command
    case FimCommand::HELP:
    {
      if (args.empty())
      {
        std::cerr << ns_cmd::ns_help::help_usage() << '\n';
        return Error("C::Missing topic for fim-help");
      }

      std::string help_topic = Pop(args.pop_front<"C::Missing argument for 'fim-help'">());
      std::string message;

      if      (help_topic == "bind")     { message = ns_cmd::ns_help::bind_usage(); }
      else if (help_topic == "boot")     { message = ns_cmd::ns_help::boot_usage(); }
      else if (help_topic == "capsule")  { message = ns_cmd::ns_help::capsule_usage(); }
      else if (help_topic == "desktop")  { message = ns_cmd::ns_help::desktop_usage(); }
      else if (help_topic == "env")      { message = ns_cmd::ns_help::env_usage(); }
      else if (help_topic == "exec")     { message = ns_cmd::ns_help::exec_usage(); }
      else if (help_topic == "instance") { message = ns_cmd::ns_help::instance_usage(); }
      else if (help_topic == "layer")    { message = ns_cmd::ns_help::layer_usage(); }
      else if (help_topic == "options")  { message = ns_cmd::ns_help::options_usage(); }
      else if (help_topic == "overlay")  { message = ns_cmd::ns_help::overlay_usage(); }
      else if (help_topic == "perms")    { message = ns_cmd::ns_help::perms_usage(); }
      else if (help_topic == "recipe")   { message = ns_cmd::ns_help::recipe_usage(); }
      else if (help_topic == "remote")   { message = ns_cmd::ns_help::remote_usage(); }
      else if (help_topic == "root")     { message = ns_cmd::ns_help::root_usage(); }
      else if (help_topic == "unshare")  { message = ns_cmd::ns_help::unshare_usage(); }
      else if (help_topic == "version")  { message = ns_cmd::ns_help::version_usage(); }
      else
      {
        return Error("C::Invalid argument for help command: {}", help_topic);
      }

      std::cout << message;
      return CmdType(CmdExit{});
    }

    case FimCommand::NONE:
    default:
      return Error("C::Unknown command");
  }
}

} // namespace ns_parser

/* vim: set expandtab fdm=marker ts=2 sw=2 tw=100 et :*/
