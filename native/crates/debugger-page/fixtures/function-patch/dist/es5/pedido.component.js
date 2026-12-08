"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.PedidoComponent = void 0;
var status_1 = require("./status");
var PedidoComponent = /** @class */ (function () {
    function PedidoComponent(form) {
        this.form = form;
        this.status = status_1.StatusPedido.Aberto;
        this.ultimo = '';
    }
    PedidoComponent.prototype.salvar = function () {
        var _this = this;
        var nome = this.form.get('nome').value;
        if (nome.length > 0) {
            this.status = status_1.StatusPedido.Aprovado;
        }
        (0, status_1.of)(nome).subscribe(function (value) {
            _this.ultimo = value;
        });
    };
    return PedidoComponent;
}());
exports.PedidoComponent = PedidoComponent;
//# sourceMappingURL=pedido.component.js.map