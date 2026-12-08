"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.StatusPedido = void 0;
exports.of = of;
var StatusPedido;
(function (StatusPedido) {
    StatusPedido["Aberto"] = "aberto";
    StatusPedido["Aprovado"] = "aprovado";
})(StatusPedido || (exports.StatusPedido = StatusPedido = {}));
function of(value) {
    return { subscribe: function (next) { return next(value); } };
}
//# sourceMappingURL=status.js.map