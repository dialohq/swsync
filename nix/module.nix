{
  pkgs,
  lib,
  config,
  swsync,
  ...
}:
let
  cfg = config.dialo.services.swsync;
  t = lib.types;
in
{
  options.dialo.services.swsync = {
    enable = lib.mkEnableOption "swsync";
    targets = lib.mkOption {
      type = t.listOf (
        t.submodule {
          options = {
            address = lib.mkOption {
              type = t.str;
            };
            port = lib.mkOption {
              type = t.int;
            };
            desiredConfig = lib.mkOption {
              type = t.path;
            };
            patch = lib.mkOption {
              type = t.path;
            };
          };
        }
      );
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.services.swsync = {
      description = "swsync — switch config reconciler";
      wantedBy = [ "multi-user.target" ];

      wants = [
        "network-online.target"
      ];
      after = [
        "network-online.target"
      ];
      unitConfig = {
        StartLimitBurst = 3;
        StartLimitIntervalSec = 60;
      };
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${swsync}/bin/swsync --config '${
          pkgs.writeText "config" (builtins.toJSON { inherit (cfg) targets; })
        }'";
        Restart = "on-failure";
        RestartSec = "5s";
        TimeoutStopSec = "5s";
        TimeoutStartSec = "30s";
      };
    };
  };
}
