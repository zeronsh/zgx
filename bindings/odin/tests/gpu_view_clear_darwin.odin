package zgx_test

import MTL "vendor:darwin/Metal"
import ui "lib:zgx"

// Clears a GPU view's frame with Metal, on the queue it's given.
gpu_clear :: proc(f: ^ui.Gpu_Frame, red, green, blue: f64) -> bool {
	if f.backend != .Metal {return false}
	queue := (^MTL.CommandQueue)(f.queue)
	buffer := queue->commandBuffer()
	pass := MTL.RenderPassDescriptor.renderPassDescriptor()
	color := pass->colorAttachments()->object(0)
	color->setTexture((^MTL.Texture)(f.texture))
	color->setLoadAction(.Clear)
	color->setClearColor({red, green, blue, 1})
	color->setStoreAction(.Store)
	buffer->renderCommandEncoderWithDescriptor(pass)->endEncoding()
	buffer->commit()
	return true
}
